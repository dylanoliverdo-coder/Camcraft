//! #7091: the through-bore credit, on a hand-cut lattice. Provenance: our
//! own fixtures - a 15 mm plate top round a Ø5.5 hole (a 32-gon: chord
//! sagitta 0.013 mm, inside the import's 0.02 mm; a D-hole; an octagon;
//! a keyed hole) and a Ø5.5 118 degree drill.

use super::*;
use crate::geometry::Point3;
use crate::stock_sim::deviate;

const R: f64 = 2.75;
const TOP: f64 = 15.0;
/// The trial model's verdict tolerance (a 0.020 mm import).
const TOL: f64 = 0.005;
/// cot(59 deg): the 118 degree point.
const COT: f64 = 0.600_860_619_027_560_4;

fn ngon(r: f64, n: usize, push: Option<(usize, f64)>) -> Vec<(f64, f64)> {
    (0..n)
        .map(|k| {
            let t = std::f64::consts::TAU * k as f64 / n as f64;
            let rr = match push {
                Some((j, d)) if j == k => r + d,
                _ => r,
            };
            (rr * t.cos(), rr * t.sin())
        })
        .collect()
}

fn fine() -> Vec<(f64, f64)> {
    ngon(R, 32, None)
}

/// A Ø5.5 D-hole: a fine arc from 30 to 330 degrees and a 60 degree flat
/// (0.37 mm deep) closing it.
fn d_hole() -> Vec<(f64, f64)> {
    (0..=150)
        .map(|k| {
            let t = (30.0 + 2.0 * k as f64).to_radians();
            (R * t.cos(), R * t.sin())
        })
        .collect()
}

/// The plate's top: a fan of quads from the hole's loop `h` out to a ring
/// of radius 7 (columns beyond it read no part and are not judged).
fn top_ring(h: &[(f64, f64)]) -> Vec<Triangle> {
    let p = |q: (f64, f64)| Point3::new(q.0, q.1, TOP);
    let o: Vec<(f64, f64)> = h
        .iter()
        .map(|q| {
            let s = 7.0 / q.0.hypot(q.1);
            (q.0 * s, q.1 * s)
        })
        .collect();
    let mut f = Vec::new();
    for k in 0..h.len() {
        let j = (k + 1) % h.len();
        f.push(Triangle::new(p(h[k]), p(o[k]), p(o[j])));
        f.push(Triangle::new(p(h[k]), p(o[j]), p(h[j])));
    }
    f
}

/// The lattice after a drill of radius `r` at `(ax, 0)` from above the top
/// to its full diameter 1 mm under the part's bottom.
fn drilled(ax: f64, r: f64) -> Dexel {
    let mut d = Dexel::block(-4.0, -4.0, 4.0, 4.0, TOP + 2.0, 0.01).expect("lattice");
    d.cut_cone(Point3::new(ax, 0.0, 20.0), Point3::new(ax, 0.0, -1.0 - r * COT), r, COT);
    d
}

fn bore(z_hi: f64) -> ThroughBore {
    ThroughBore { x: 0.0, y: 0.0, r: R, z_lo: 0.0, z_hi }
}

fn cleared(c: &[(ThroughBore, usize)]) -> usize {
    c.iter().map(|(_, n)| n).sum()
}

/// The verdict's gouge count before the credit, the verdict after it,
/// and how many columns the credit cleared.
fn judged(dex: &Dexel, facets: &[Triangle], b: ThroughBore) -> (usize, Deviation, usize) {
    let mut dev = deviate(dex, facets, TOL).expect("verdict");
    let before = dev.gouge_cells;
    let n = cleared(&credit_through_bores(&mut dev, dex, facets, &[b]));
    (before, dev, n)
}

#[test]
fn a_true_size_drill_on_the_axis_is_no_gouge_on_the_chords() {
    let (before, dev, n) = judged(&drilled(0.0, R), &top_ring(&fine()), bore(TOP));
    assert!(before > 0, "the fixture convicts the chord band without the credit");
    assert_eq!(n, before, "every cleared column is counted for its bore");
    assert_eq!(dev.gouge_cells, 0, "{dev:?}");
    assert_eq!(dev.max_gouge, 0.0);
    assert!(dev.max_gouge_at.is_none());
    assert!(dev.gouge_volume.abs() < 1e-12);
}

#[test]
fn a_drill_off_the_axis_still_gouges_past_the_true_circle() {
    let (before, dev, _) = judged(&drilled(0.15, R), &top_ring(&fine()), bore(TOP));
    assert!(dev.gouge_cells > 0 && dev.gouge_cells < before, "{} of {before}", dev.gouge_cells);
    let at = dev.max_gouge_at.expect("located");
    assert!(at.x.hypot(at.y) >= R, "the worst cell stands outside the true circle: {at:?}");
}

#[test]
fn a_d_hole_or_an_octagon_is_not_round_and_its_flats_still_gouge() {
    for (what, h) in [("D-hole", d_hole()), ("octagon", ngon(R, 8, None))] {
        let facets = top_ring(&h);
        assert_eq!(bore(TOP).trusted_radius(&facets), None, "{what}");
        let (before, dev, n) = judged(&drilled(0.0, R), &facets, bore(TOP));
        assert!(before > 0 && n == 0 && dev.gouge_cells == before, "{what}: {} of {before}", dev.gouge_cells);
    }
}

#[test]
fn a_vertex_inside_the_bore_refuses_it() {
    // A key 0.3 mm into the bore: one vertex added between two of the
    // fine loop's, so no gap between the wall's own vertices widens.
    let mut h = fine();
    let t = std::f64::consts::TAU * 5.5 / 32.0;
    h.insert(6, ((R - 0.3) * t.cos(), (R - 0.3) * t.sin()));
    let facets = top_ring(&h);
    assert_eq!(bore(TOP).trusted_radius(&facets), None);
    let (before, dev, n) = judged(&drilled(0.0, R), &facets, bore(TOP));
    assert_eq!((n, dev.gouge_cells), (0, before));
}

#[test]
fn a_column_deeper_in_the_circle_than_a_chord_keeps_its_verdict() {
    // A face at the bottom closes the hole: the mesh has part (Z 0) under
    // the whole bore. Only the chord band is the credit's to clear.
    let mut facets = top_ring(&fine());
    let q = |x: f64, y: f64| Point3::new(x, y, 0.0);
    facets.push(Triangle::new(q(-20.0, -20.0), q(20.0, -20.0), q(0.0, 40.0)));
    let (_, dev, n) = judged(&drilled(0.0, R), &facets, bore(TOP));
    assert!(n > 0, "the chord band is still cleared");
    let at = dev.max_gouge_at.expect("the floor's gouge stands");
    assert!(at.x.hypot(at.y) < R - BORE_SAGITTA_LIMIT, "{at:?}");
}

#[test]
fn a_part_top_above_the_bore_entry_keeps_its_verdict() {
    // The bore's wall runs Z 0..14 under a top at 15: the wall is found
    // and round, but the part stands above its entry.
    let h = fine();
    let mut facets = top_ring(&h);
    let q = |p: (f64, f64), z: f64| Point3::new(p.0, p.1, z);
    for k in 0..h.len() {
        let j = (k + 1) % h.len();
        facets.push(Triangle::new(q(h[k], 0.0), q(h[j], 0.0), q(h[j], TOP - 1.0)));
    }
    let b = bore(TOP - 1.0);
    assert!(b.trusted_radius(&facets).is_some(), "the wall is trusted");
    let (before, dev, n) = judged(&drilled(0.0, R), &facets, b);
    assert!(before > 0);
    assert_eq!((n, dev.gouge_cells), (0, before));
}

#[test]
fn a_wall_vertex_off_the_circle_shrinks_the_trusted_radius() {
    let b = bore(TOP);
    let r = b.trusted_radius(&top_ring(&ngon(R, 32, Some((3, 0.015))))).expect("still round within the limit");
    assert!((r - (R - 0.015)).abs() < 1e-9, "{r}");
    let round = b.trusted_radius(&top_ring(&fine())).expect("round");
    assert!((round - R).abs() < 1e-9, "{round}");
}

#[test]
fn a_wall_off_the_circle_past_the_limit_or_missing_credits_nothing() {
    let facets = top_ring(&ngon(R, 32, Some((3, BORE_FIT_LIMIT + 0.005))));
    assert_eq!(bore(TOP).trusted_radius(&facets), None);
    let (before, dev, n) = judged(&drilled(0.0, R), &facets, bore(TOP));
    assert_eq!((n, dev.gouge_cells), (0, before), "an untrusted bore credits nothing");
    let far = ThroughBore { x: 20.0, ..bore(TOP) };
    assert_eq!(far.trusted_radius(&top_ring(&fine())), None, "no wall vertex on its circle");
}

#[test]
fn a_two_sided_count_leaves_no_count_without_a_column() {
    // A carried verdict counts a column once per side; the credit reads
    // the aggregates again from the columns it leaves.
    let dex = drilled(0.0, R);
    let facets = top_ring(&fine());
    let mut dev = deviate(&dex, &facets, TOL).expect("verdict");
    dev.gouge_cells *= 2;
    dev.gouge_volume *= 2.0;
    assert!(cleared(&credit_through_bores(&mut dev, &dex, &facets, &[bore(TOP)])) > 0);
    assert_eq!(dev.gouge_cells, 0, "{dev:?}");
    assert!(dev.gouge_volume.abs() < 1e-12 && dev.max_gouge_at.is_none());
}

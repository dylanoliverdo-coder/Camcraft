//! Pins of law (c)'s disc index (#5625, the #5808 review): each disc is stored once, and a sample reads the same discs, in the same order, as the copy-per-cell index it replaced; our own tests.

use std::collections::HashMap;

use super::disc_index::{Disc, DiscIndex};
use super::sample_grid::{SPAN_LIMIT, cell_index, query_margin};
use crate::geo2d::Point2;

fn disc(x: f64, y: f64, rad: f64) -> Disc {
    Disc {
        pc: Point2::new(x, y),
        rad,
        r2: rad * rad,
        tip: Point2::new(x, y),
        kerf2: 0.0,
        h0: 0.0,
        mov: 0,
        group: 0,
        slot: 0,
        upto: 0,
        partial: None,
    }
}

/// The index #5808 first shipped: each disc copied into every cell of
/// its box. Kept here as the reference answer only.
/// Returns the answer of every sample in `samples`.
fn copy_per_cell(discs: &[Disc], cell: f64, samples: &[Point2]) -> Vec<Vec<usize>> {
    let cell = if cell.is_finite() && cell > 0.0 { cell } else { f64::NAN };
    let mut buckets: HashMap<(i64, i64), Vec<usize>> = HashMap::new();
    let mut always = Vec::new();
    for (id, d) in discs.iter().enumerate() {
        let m = query_margin(d.rad, d.pc.x, d.pc.y);
        let lo = (cell_index(d.pc.x - m, cell), cell_index(d.pc.y - m, cell));
        let hi = (cell_index(d.pc.x + m, cell), cell_index(d.pc.y + m, cell));
        let (Some(x0), Some(y0), Some(x1), Some(y1)) = (lo.0, lo.1, hi.0, hi.1) else {
            always.push(id);
            continue;
        };
        if x1.saturating_sub(x0) > SPAN_LIMIT || y1.saturating_sub(y0) > SPAN_LIMIT {
            always.push(id);
            continue;
        }
        for ix in x0..=x1 {
            for iy in y0..=y1 {
                buckets.entry((ix, iy)).or_default().push(id);
            }
        }
    }
    samples
        .iter()
        .map(|q| {
            let (Some(ix), Some(iy)) = (cell_index(q.x, cell), cell_index(q.y, cell)) else {
                return (0..discs.len()).collect();
            };
            let mut out = buckets.get(&(ix, iy)).cloned().unwrap_or_default();
            out.extend(always.iter().copied());
            out
        })
        .collect()
}

/// A small deterministic generator (no new dependency).
struct Lcg(u64);

impl Lcg {
    fn unit(&mut self) -> f64 {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (self.0 >> 11) as f64 / (1u64 << 53) as f64
    }
}

/// The review's probe A in small: a long feed path whose shank (r5) and
/// holder (r15) discs at cell 2.5 each covered up to 13 x 13 cells. The
/// index must hold one id per disc, not one per covered cell.
#[test]
fn a_long_path_of_holder_discs_is_stored_once_per_disc() {
    let mut discs = Vec::new();
    for k in 0..50_000 {
        let x = 0.1 * f64::from(k);
        discs.push(disc(x, 0.0, 5.0));
        discs.push(disc(x, 0.0, 15.0));
    }
    let n = discs.len();
    let index = DiscIndex::new(discs, 2.5);
    assert_eq!(index.stored_entries(), n, "one stored id per disc, whatever its box covers");
}

#[test]
fn every_sample_reads_the_discs_and_order_of_the_copy_per_cell_index() {
    let mut rng = Lcg(5625);
    let mut discs: Vec<Disc> = (0..600)
        .map(|_| {
            let x = -60.0 + 120.0 * rng.unit();
            let y = -60.0 + 120.0 * rng.unit();
            let rad = if rng.unit() < 0.5 { 0.05 + 6.0 * rng.unit() } else { 10.0 + 12.0 * rng.unit() };
            disc(x, y, rad)
        })
        .collect();
    // Discs the grid cannot bound: asked of every sample.
    discs.push(disc(f64::NAN, 0.0, 3.0));
    discs.push(disc(1.0e300, 0.0, 3.0));
    discs.push(disc(0.0, 0.0, 1.0e6));
    // Discs on exact cell edges, where rounding would show first.
    for k in -8i32..=8 {
        discs.push(disc(2.5 * f64::from(k), -2.5 * f64::from(k), 2.5 * f64::from(k.abs())));
    }
    let mut samples: Vec<Point2> =
        (0..3000).map(|_| Point2::new(-80.0 + 160.0 * rng.unit(), -80.0 + 160.0 * rng.unit())).collect();
    for k in -40..=40 {
        samples.push(Point2::new(2.5 * f64::from(k), 2.5 * f64::from(-k)));
    }
    samples.push(Point2::new(f64::NAN, 1.0));
    samples.push(Point2::new(1.0e300, 1.0));
    for cell in [2.5, 0.7, 9.0] {
        let want = copy_per_cell(&discs, cell, &samples);
        let copy: Vec<Disc> = discs.iter().map(|d| disc(d.pc.x, d.pc.y, d.rad)).collect();
        let index = DiscIndex::new(copy, cell);
        assert_eq!(index.stored_entries(), discs.len(), "cell {cell}");
        let mut got = Vec::new();
        for (q, want) in samples.iter().zip(&want) {
            index.cover(*q, &mut got);
            assert_eq!(&got, want, "cell {cell}, sample {q:?}");
        }
    }
}

/// #9327: [`DiscIndex::reach`] answers the discs of the cover whose ring holds
/// the sample, in its order: also for a leaning band (its centre is not the
/// tip), a sample on the rim, and what the grid cannot place.
#[test]
fn a_reach_is_the_cover_filtered_by_the_ring_of_each_disc() {
    let mut rng = Lcg(9327);
    let ring = |x: f64, y: f64, rad: f64, off: f64, kerf: f64| Disc {
        tip: Point2::new(x + off, y),
        kerf2: kerf * kerf,
        ..disc(x, y, rad)
    };
    let mut layout: Vec<[f64; 5]> = (0..400)
        .map(|_| [-60.0 + 120.0 * rng.unit(), -60.0 + 120.0 * rng.unit(), 0.5 + 15.0 * rng.unit(), 4.0 * rng.unit(), 5.0 * rng.unit()])
        .collect();
    layout.extend([[f64::NAN, 0.0, 3.0, 0.0, 1.0], [1.0e300, 0.0, 3.0, 0.0, 1.0], [0.0, 0.0, 1.0e6, 0.0, 3.0]]);
    layout.extend((-8i32..=8).map(|k| [2.5 * f64::from(k), 0.0, 2.5, 0.0, 1.0]));
    let mut samples: Vec<Point2> =
        (0..3000).map(|_| Point2::new(-80.0 + 160.0 * rng.unit(), -80.0 + 160.0 * rng.unit())).collect();
    samples.extend((-40..=40).map(|k| Point2::new(2.5 * f64::from(k), 0.0)));
    samples.extend([Point2::new(f64::NAN, 1.0), Point2::new(1.0e300, 1.0)]);
    for cell in [2.5, 0.7, 9.0, 0.0] {
        let index = DiscIndex::new(layout.iter().map(|&[x, y, r, o, k]| ring(x, y, r, o, k)).collect(), cell);
        let (mut cover, mut got, mut held) = (Vec::new(), Vec::new(), 0usize);
        for q in &samples {
            index.cover(*q, &mut cover);
            cover.retain(|&k| {
                let d = index.disc(k).expect("an id of the index");
                let d2 = |p: Point2| (q.x - p.x) * (q.x - p.x) + (q.y - p.y) * (q.y - p.y);
                !(d2(d.pc) > d.r2 || d2(d.tip) <= d.kerf2)
            });
            index.reach(*q, &mut got);
            assert_eq!(got, cover, "cell {cell}, sample {q:?}");
            held += got.len();
        }
        assert!(held > 1000, "the rings hold samples: {held}");
    }
}

#[test]
fn a_bad_cell_width_asks_every_disc_of_every_sample() {
    let discs = vec![disc(0.0, 0.0, 1.0), disc(5.0, 5.0, 2.0)];
    let index = DiscIndex::new(discs, 0.0);
    let mut got = Vec::new();
    index.cover(Point2::new(0.0, 0.0), &mut got);
    assert_eq!(got, vec![0, 1]);
}

/// #7104: the bit map of disc boxes holds every cell of every box, its
/// bounding rectangle's outer rows and columns included. Each cell centre
/// from two cells outside the rectangle to two cells inside its far edge
/// reads the copy-per-cell answer, for a lone disc, two discs that stretch
/// the rectangle, and both at negative coordinates.
#[test]
fn every_cell_on_the_rim_of_the_box_map_reads_the_copy_per_cell_answer() {
    let cell = 1.25;
    for layout in [vec![(3.1, 2.2, 2.0)], vec![(3.1, 2.2, 2.0), (17.3, -6.4, 3.1)], vec![(-41.7, -13.9, 2.6), (-30.2, -2.5, 1.4)]] {
        let discs: Vec<Disc> = layout.iter().map(|&(x, y, r)| disc(x, y, r)).collect();
        let (mut lo, mut hi) = ((f64::MAX, f64::MAX), (f64::MIN, f64::MIN));
        for d in &discs {
            lo = (lo.0.min(d.pc.x - d.rad), lo.1.min(d.pc.y - d.rad));
            hi = (hi.0.max(d.pc.x + d.rad), hi.1.max(d.pc.y + d.rad));
        }
        let at = |v: f64| (v / cell).floor();
        let mut samples = Vec::new();
        for ix in (at(lo.0) as i64 - 2)..=(at(hi.0) as i64 + 2) {
            for iy in (at(lo.1) as i64 - 2)..=(at(hi.1) as i64 + 2) {
                samples.push(Point2::new((ix as f64 + 0.5) * cell, (iy as f64 + 0.5) * cell));
            }
        }
        let want = copy_per_cell(&discs, cell, &samples);
        let index = DiscIndex::new(layout.iter().map(|&(x, y, r)| disc(x, y, r)).collect(), cell);
        let mut got = Vec::new();
        for (q, want) in samples.iter().zip(&want) {
            index.cover(*q, &mut got);
            assert_eq!(&got, want, "{layout:?}, sample {q:?}");
        }
        assert!(want.iter().any(|w| !w.is_empty()), "the boxes hold samples");
    }
}

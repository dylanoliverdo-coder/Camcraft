//! Sub-step uncut-core check inside a lateral rapid's capsule (#9318).
//!
//! [`super::rapids`] marches the rapid at spacing `d / RINGS` and samples
//! concentric rings at the same radial pitch. A narrow uncut core or rib
//! thinner than `d / RINGS` (such as the core left at the centre of a
//! Circular pocket before its inner pass) can fall between every station
//! and ring sample. Once the march passes, this backstop subdivides the
//! rapid's capsule (`dist <= d`) by quadtree, pruning any square wholly
//! cleared by one earlier chord (plus island clearance when a 3D model is
//! present) until any uncut core down to `MIN_HALF` is sampled.
//!
//! Slack: [`Rest`] keeps an arc as chords that stand up to one gouge tolerance
//! inside it, and a posted point is rounded. So two passes that touch can read
//! as a hair of stock between them. A cut thus counts as one gouge tolerance
//! wider here. At the usual 0.01 mm a core has to be wider than about 0.05 mm
//! to be found; one that thin is a burr, not stock.
//!
//! Air: a square with no edge of the stock outline in it is all stock or all
//! air, so the open air beside a round, hollow or bent stock is dropped at once.
//!
//! Rim: the tool is only some hundredths of a millimetre narrower than its own
//! cut, so a square over the rim of the rapid is inside a cut as a whole only
//! when it is almost the smallest one. But only its part inside the capsule
//! counts: a cut whose centre line runs along that piece of the rapid clears it
//! ([`along_cut`]). A rapid back through its own slot thus needs few squares.
//!
//! Bounded: a rapid that needs more than [`max_squares`] squares fails closed
//! and is convicted, as one with too many stations is. A seam between two
//! passes, or a wall of the part at the rim, needs small squares along its whole
//! length, so the limit grows with the rapid up to a fixed top. The generation job's
//! stop flag ([`crate::stop`]) ends the read early; the job is then refused as
//! a whole, so the silent answer is never used as a verdict.
//!
//! Bar: a declared round that lies on its side has metal over its mesh and beside
//! the outline. There [`super::rapids`] asks a second time with the bar as the
//! stock ([`Ground::Bar`], #9421), beside the read of the outline and not in its
//! place.
//!
//! Provenance: our own conservative rest-model geometry on the capsule
//! sweep; no vendor material consulted.

use std::collections::HashMap;
use std::rc::Rc;

use super::laws::{dist2_seg, dist2_segs};
use super::probe::Cutter;
use super::rest::{Cut, Rest};
use super::round_bar::RoundBar;
use super::slice_index::IndexedSlice;

use crate::geo2d::{Point2, Region};

/// Smallest quadtree half-side, mm; keeps leaf centers dense enough to hit
/// any core wider than `2 * MIN_HALF` while capping work on tangent seams.
pub(super) const MIN_HALF: f64 = 0.01;

/// The squares that each rapid may need, whatever its length.
const BASE_SQUARES: usize = 1 << 18;

/// The squares that each millimetre of the rapid may need on top of that.
const SQUARES_PER_MM: f64 = 2048.0;

/// The most squares for a rapid of any length: this bounds the time.
const TOP_SQUARES: usize = 1 << 22;

/// The most squares that a rapid of `len` mm may need. Past this the answer is a
/// refusal, never a silent pass.
pub(super) fn max_squares(len: f64) -> usize {
    // The cast saturates, and a NaN gives 0.
    BASE_SQUARES.saturating_add((len * SQUARES_PER_MM) as usize).min(TOP_SQUARES)
}

/// The stop flag is read once for this many squares.
pub(super) const STOP_EVERY: usize = 256;

pub(super) struct IslandView {
    slice: Rc<IndexedSlice>,
    edges: Vec<(Point2, Point2)>,
}

/// The part islands that one read cut, by the height of the plane.
pub(super) type Islands = HashMap<u64, Option<IslandView>>;

/// The uncut stock that one read is asked about.
#[derive(Clone, Copy)]
pub(super) enum Ground {
    /// The outline of the stock, up to the one top of the context.
    Outline,
    /// A round bar, up to its own height over each point (#9421).
    Bar(RoundBar),
}

impl Ground {
    /// The box around the stock, seen from +Z.
    fn bounds(&self, outline: &Region) -> Option<(Point2, Point2)> {
        match self {
            Self::Outline => outline.bounds(),
            Self::Bar(bar) => Some(bar.shadow()),
        }
    }

    /// The top of the uncut stock over `p`; `None` in air.
    fn top_at(&self, rest: &Rest, p: Point2) -> Option<f64> {
        match self {
            Self::Outline => rest.in_stock(p).then_some(rest.cx().stock_top_z),
            Self::Bar(bar) => bar.top_at(p),
        }
    }
}

/// Returns `true` when the swept capsule of radius `d` along `a -> b` (the
/// `way`) at height `low` contains a point of `ground` where the stock that the
/// cuts before move `i` left stands strictly above
/// `low + cutter.lift_at(dist(q, a..b))`.
pub(super) fn uncut_in_capsule(
    rest: &Rest,
    cutter: &Cutter,
    ground: Ground,
    (a, b): (Point2, Point2),
    low: f64,
    d: f64,
    i: usize,
) -> bool {
    let cx = rest.cx();
    if !(d.is_finite()
        && d > 0.0
        && low.is_finite()
        && a.x.is_finite()
        && a.y.is_finite()
        && b.x.is_finite()
        && b.y.is_finite()
        && cx.stock_top_z.is_finite()
        && cx.tool.radius.is_finite()
        && cx.tool.radius > 0.0)
    {
        return false;
    }
    let max_lift = cutter.lift_at(d);
    if !max_lift.is_finite() {
        return false;
    }
    let stock_region = cx.stock.unwrap_or(cx.region);
    let Some((s_lo, s_hi)) = ground.bounds(stock_region) else {
        return false;
    };
    let x0 = (a.x.min(b.x) - d).max(s_lo.x);
    let x1 = (a.x.max(b.x) + d).min(s_hi.x);
    let y0 = (a.y.min(b.y) - d).max(s_lo.y);
    let y1 = (a.y.max(b.y) + d).min(s_hi.y);
    if x0 > x1 || y0 > y1 {
        return false;
    }

    // The cutter's radius with the slack of the module text.
    let slack = if cx.gouge_tol.is_finite() { cx.gouge_tol.max(0.0) } else { 0.0 };
    let r = cx.tool.radius + slack;
    let r2 = (r + 1e-9) * (r + 1e-9);
    let cuts = rest.cut();
    let cap_hi_z = low + max_lift;
    let local: Vec<usize> = rest
        .near_capsule(a, b, d + slack)
        .into_iter()
        .filter(|&k| {
            cuts.get(k).is_some_and(|c| {
                c.3 < i
                    && c.2 <= cap_hi_z
                    && c.0.x.max(c.1.x) + r >= x0
                    && c.0.x.min(c.1.x) - r <= x1
                    && c.0.y.max(c.1.y) + r >= y0
                    && c.0.y.min(c.1.y) - r <= y1
            })
        })
        .collect();

    let min_half = cx.gouge_tol.max(MIN_HALF).min(d * 0.25).max(0.005);
    let root_half = 0.5 * (x1 - x0).max(y1 - y0).max(min_half * 2.0);
    let root_cx = 0.5 * (x0 + x1);
    let root_cy = 0.5 * (y0 + y1);
    let cap_box = (Point2::new(x0, y0), Point2::new(x1, y1));
    let mut islands: Islands = HashMap::new();
    let walls = match ground {
        Ground::Outline => stock_walls(stock_region, a, b, d, Point2::new(root_cx, root_cy), root_half * std::f64::consts::SQRT_2),
        Ground::Bar(_) => Some(Vec::new()),
    };
    let Some(walls) = walls else {
        return false;
    };
    let mut stack = vec![(root_cx, root_cy, root_half, local, walls)];

    let limit = max_squares((b.x - a.x).hypot(b.y - a.y));
    let mut squares = 0_usize;
    while let Some((px, py, half, chords, walls)) = stack.pop() {
        if squares.is_multiple_of(STOP_EVERY) && crate::stop::requested() {
            return false;
        }
        squares += 1;
        if squares > limit {
            return true;
        }
        let p = Point2::new(px, py);
        let hd = half * std::f64::consts::SQRT_2;
        let d2_seg = dist2_seg(p, a, b);
        let reach_cap = d + hd;
        if d2_seg > reach_cap * reach_cap {
            continue;
        }
        if px + half < s_lo.x || px - half > s_hi.x || py + half < s_lo.y || py - half > s_hi.y {
            continue;
        }

        let top = ground.top_at(rest, p);
        // The stock in the square is not over `high`.
        let high = match ground {
            // No wall of the stock comes into the square: it is all stock or all air.
            Ground::Outline => (top.is_some() || !walls.is_empty()).then_some(cx.stock_top_z),
            Ground::Bar(bar) => bar.top_near(p, hd),
        };
        let Some(high) = high else {
            continue;
        };

        let d_seg = d2_seg.sqrt();
        if let Some(top) = top.filter(|_| d_seg <= d) {
            let tip = low + cutter.lift_at(d_seg);
            if tip < top {
                let cleared = highest(cuts, &chords, p, tip, r2)
                    .is_some_and(|c| cx.model.is_none_or(|f| !rest.island_holds(f, c.2, p, c.3)));
                if rest.law_failed() {
                    return false;
                }
                if !cleared {
                    return true;
                }
            }
        }

        if half <= min_half {
            continue; // the smallest square: its centre decided
        }
        let min_rho = (d_seg - hd).max(0.0);
        let min_tip = low + cutter.lift_at(min_rho);
        if min_tip >= high {
            continue;
        }
        let whole = if r > hd { highest(cuts, &chords, p, min_tip, (r - hd) * (r - hd)) } else { None };
        let cover = whole.or_else(|| along_cut(cuts, &chords, min_tip, piece_near(a, b, p, hd), r - d));
        let covered = cover.is_some_and(|c| clear_of_island(rest, c, p, hd, cap_box, &mut islands));
        if rest.law_failed() {
            return false;
        }
        if covered {
            continue;
        }

        let child_half = half * 0.5;
        let child_reach = r + child_half * std::f64::consts::SQRT_2 + 1e-9;
        let child_reach2 = child_reach * child_reach;
        for (sx, sy) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
            let cx_q = px + sx * child_half;
            let cy_q = py + sy * child_half;
            let q = Point2::new(cx_q, cy_q);
            let child_chords: Vec<usize> = chords
                .iter()
                .copied()
                .filter(|&k| {
                    cuts.get(k)
                        .is_some_and(|c| dist2_seg(q, c.0, c.1) <= child_reach2)
                })
                .collect();
            let child_walls = walls_near(&walls, q, child_half * std::f64::consts::SQRT_2);
            stack.push((cx_q, cy_q, child_half, child_chords, child_walls));
        }
    }
    false
}

/// One edge of the stock outline.
pub(super) type Wall = (Point2, Point2);

/// The edges of `stock` that come into the disc of radius `reach` about `c`,
/// or `None` where the whole capsule of radius `d` along `a -> b` is in air:
/// no edge comes into it, and it starts outside the stock. That answer keeps a
/// long rapid with its rim on a wall from a row of small squares.
fn stock_walls(stock: &Region, a: Point2, b: Point2, d: f64, c: Point2, reach: f64) -> Option<Vec<Wall>> {
    let mut all = Vec::new();
    for lp in stock.loops() {
        let pts = lp.points();
        all.extend(pts.iter().copied().zip(pts.iter().copied().cycle().skip(1)));
    }
    if !stock.contains(a) && all.iter().all(|&(p, q)| dist2_segs(a, b, p, q) > d * d) {
        return None;
    }
    Some(walls_near(&all, c, reach))
}

/// The edges of `walls` that come into the disc of radius `reach` about `c`.
pub(super) fn walls_near(walls: &[Wall], c: Point2, reach: f64) -> Vec<Wall> {
    let reach = reach + 1e-9;
    walls.iter().copied().filter(|&(p, q)| dist2_seg(c, p, q) <= reach * reach).collect()
}

/// The highest cut at or under `tip` that reaches `p`. It alone decides: the
/// chords ascend in Z, and a part island only shrinks as Z rises, so where this
/// cut leaves an island each deeper one does too. A 3D path has a plane of its
/// own for almost each chord, and this reads one of them for each square.
pub(super) fn highest<'r>(cuts: &'r [Cut], chords: &[usize], p: Point2, tip: f64, reach2: f64) -> Option<&'r Cut> {
    chords.iter().rev().filter_map(|&k| cuts.get(k)).find(|c| c.2 <= tip && dist2_seg(p, c.0, c.1) <= reach2)
}

/// The piece of `a -> b` that holds the nearest point of each `q` with
/// `dist(q, p) <= hd`: the nearest point on a segment moves no more than `q`.
pub(super) fn piece_near(a: Point2, b: Point2, p: Point2, hd: f64) -> (Point2, Point2) {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let len = dx.hypot(dy);
    if len <= 0.0 {
        return (a, b);
    }
    let (ux, uy) = (dx / len, dy / len);
    let s = ((p.x - a.x) * ux + (p.y - a.y) * uy).clamp(0.0, len);
    let on = |s: f64| Point2::new(a.x + ux * s, a.y + uy * s);
    (on((s - hd).max(0.0)), on((s + hd).min(len)))
}

/// The highest cut at or under `tip` whose centre line stays within `margin` of
/// the whole `piece` of the rapid. The distance to a segment is convex, so the
/// two ends decide. A point within `d` of the piece is then within `d + margin`
/// of the cut: with `margin = r - d` the cut clears it.
pub(super) fn along_cut<'r>(cuts: &'r [Cut], chords: &[usize], tip: f64, piece: (Point2, Point2), margin: f64) -> Option<&'r Cut> {
    if margin <= 0.0 {
        return None;
    }
    let near = |c: &Cut, q: Point2| dist2_seg(q, c.0, c.1) <= margin * margin;
    chords.iter().rev().filter_map(|&k| cuts.get(k)).find(|c| c.2 <= tip && near(c, piece.0) && near(c, piece.1))
}

/// True when no part island at `c.2` intersects the disc of radius `hd` about `p`.
pub(super) fn clear_of_island(
    rest: &Rest,
    c: &Cut,
    p: Point2,
    hd: f64,
    cap_box: (Point2, Point2),
    islands: &mut Islands,
) -> bool {
    let Some(f) = rest.cx().model else {
        return true;
    };
    let key = c.2.to_bits();
    let entry = islands.entry(key).or_insert_with(|| {
        let slice = rest.island_slice(f, c.2, c.3)?;
        let (lo, hi) = cap_box;
        // The root square is never under two smallest squares wide.
        let pad = (hi.x - lo.x).max(hi.y - lo.y).max(8.0 * MIN_HALF);
        let mut edges = Vec::new();
        for lp in slice.region().loops() {
            let pts = lp.points();
            if pts.len() < 2 {
                continue;
            }
            for j in 0..pts.len() {
                let a = pts[j];
                let b = pts[(j + 1) % pts.len()];
                if a.x.max(b.x) >= lo.x - pad
                    && a.x.min(b.x) <= hi.x + pad
                    && a.y.max(b.y) >= lo.y - pad
                    && a.y.min(b.y) <= hi.y + pad
                {
                    edges.push((a, b));
                }
            }
        }
        Some(IslandView { slice, edges })
    });
    let Some(view) = entry.as_ref() else {
        return false;
    };
    if view.slice.contains(p) {
        return false;
    }
    let hd2 = hd * hd;
    !view.edges.iter().any(|&(e0, e1)| dist2_seg(p, e0, e1) <= hd2)
}

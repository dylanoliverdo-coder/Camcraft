//! Split from `machining2d.rs` by M5.0.1; structure only.

use crate::geo2d::{Point2, Region};

use super::face::GenError;
use super::ring_chain::{Piece, chain_pass, chain_pieces, interior_out, ring_family};

/// Does the open chord `a -> b` properly cross the path through `pts`
/// (closed by a final segment back to `pts[0]` when `closed`)? Proper
/// means strictly inside both segments - a chord meeting the path at a
/// vertex, running along an edge, or grazing a corner is not a crossing.
///
/// This is deliberately exactly `verify`'s Crossing criterion restricted
/// to one chord against a polyline: crossing products are the same strict
/// sign tests on the same coordinates, so a chord this law accepts can
/// never come back as a verify warning, and a chord it rejects would
/// have. Join decisions made with it agree with the audit that judges
/// them afterwards.
pub(crate) fn chord_crosses_path(a: Point2, b: Point2, pts: &[Point2], closed: bool) -> bool {
    let (ux, uy) = (b.x - a.x, b.y - a.y);
    let n = pts.len();
    if ux == 0.0 && uy == 0.0 || n < 2 {
        return false;
    }
    let m = if closed { n } else { n - 1 };
    for i in 0..m {
        let (c, d) = (pts[i], pts[(i + 1) % n]);
        let s1 = ux * (c.y - a.y) - uy * (c.x - a.x);
        let s2 = ux * (d.y - a.y) - uy * (d.x - a.x);
        if s1 == 0.0 || s2 == 0.0 || (s1 > 0.0) == (s2 > 0.0) {
            continue;
        }
        let (vx, vy) = (d.x - c.x, d.y - c.y);
        let t1 = vx * (a.y - c.y) - vy * (a.x - c.x);
        let t2 = vx * (b.y - c.y) - vy * (b.x - c.x);
        if t1 != 0.0 && t2 != 0.0 && (t1 > 0.0) != (t2 > 0.0) {
            return true;
        }
    }
    false
}

/// Concentric rings marching inward: ring k is the cutter-center area
/// eroded by `k * stepover`, travelled closed (`ring_chain::ring_family`).
///
/// Chaining the rings into as few passes as the floor allows is a
/// two-phase business. `chord_clears` proves a join chord stays inside
/// the cutter-center area, but on a holed region (an island, a boss) the
/// area's own loops run *through* it: a chord from the outer family to a
/// hole family crosses every ring in between, and `verify` will report
/// each crossing at the cut depth. Phase 1 therefore plans the whole
/// ring family of the level before a single join is made; phase 2
/// chains rings only along chords that clear the area AND cross none of
/// the level's planned rings nor any other join chord (chords built by
/// different chains can cross without touching any loop - the sweep in
/// `ring_chain::chain_pieces` cuts such pairs into separate passes). Rings that cannot be
/// joined honestly run as separate passes, and the caller hops them
/// with rapids and a plunge - the same fallback `chord_clears` alone
/// already forced.
pub(super) fn waterline_passes(center: &Region, stepover: f64, climb: bool) -> Result<Vec<Vec<Point2>>, GenError> {
    let (lo, hi) = match center.bounds() {
        Some(b) => b,
        None => return Err(GenError::Empty("empty pocket region".into())),
    };
    // #6069: the ring count is known before a single ring is offset -
    // refuse a plan past the pass budget by name, as the face, levels
    // and circular ladders do, before the loop allocates.
    ring_budget(center, lo, hi, stepover)?;
    // Phase 1: every loop of every ring, then interior-out.
    let mut pieces: Vec<Piece> = ring_family(center, stepover, climb)?
        .into_iter()
        .map(|(k, pts)| Piece { k, pts, closed: true })
        .collect();
    interior_out(&mut pieces);
    // #7121: a shattered letter center is hundreds of separate pieces.
    // A chord from one piece to another leaves the material, and
    // `chord_clears` refuses it after walking every edge. Doing that
    // for every pair is cubic in the piece count (40 pieces 130 ms, 80
    // pieces 771 ms, 160 pieces 5.8 s, 400 pieces no answer in 10 s,
    // one level, debug). Pieces that are not the same one are skipped
    // before that walk. The chains stay the same: a skipped candidate
    // would have failed `chord_clears`.
    let homes = loop_homes(center, &pieces)?;
    // Phase 2: chain.
    let chains = chain_pieces(&pieces, center, &homes);
    Ok(chains.iter().map(|chain| chain_pass(&pieces, chain)).collect())
}

/// The connected piece of `center` that holds each planned loop, or
/// `None` when the loop's entry is not in exactly one piece. A chord
/// between two pieces leaves the material, so the chain search skips
/// that pair (#7121). One piece - a plain pocket, or a pocket and its
/// holes - keeps every candidate, and the chains are unchanged.
fn loop_homes(center: &Region, loops: &[Piece]) -> Result<Vec<Option<u32>>, GenError> {
    let pieces = center.loops().iter().filter(|l| l.area() > 0.0).count();
    if pieces <= 1 {
        return Ok(vec![Some(0); loops.len()]);
    }
    let parts = super::pocket_hsm::components(center)?;
    if parts.len() <= 1 {
        return Ok(vec![Some(0); loops.len()]);
    }
    let mut homes = Vec::with_capacity(loops.len());
    for l in loops {
        let p = l.start();
        let mut home = None;
        for (i, part) in parts.iter().enumerate() {
            if part.contains(p) || super::ring::on_boundary(part, p) {
                if home.is_some() {
                    home = None;
                    break;
                }
                home = Some(i as u32);
            }
        }
        homes.push(home);
    }
    Ok(homes)
}

/// Refuses a `stepover` that would tile `center` (bounds `lo`..`hi`) in
/// more rings than [`super::MAX_PASSES`] (#6069). Ring k is non-empty
/// only while `k * stepover` is under the area's inradius, so the ring
/// count is the inradius over the step, plus the area itself. The
/// inradius is bounded twice: the inscribed disc fits the bounding box
/// (half its smaller side) and its area fits the region's (`pi r^2 <=
/// area`); the smaller bound keeps a long thin diagonal slot, whose box
/// is large, from being refused for rings it never tiles.
pub(super) fn ring_budget(center: &Region, lo: Point2, hi: Point2, stepover: f64) -> Result<(), GenError> {
    let boxed = 0.5 * (hi.x - lo.x).min(hi.y - lo.y);
    let disc = (center.area().abs() / std::f64::consts::PI).sqrt();
    super::face::pass_budget("stepover", boxed.min(disc), stepover)
}

/// Intersect the horizontal line `y` with `region`'s loops and pair the
/// crossings by even-odd parity: the cut intervals of one scanline.
/// Crossing rule matches `Region::contains` exactly (lower endpoint
/// inclusive); when the row is the region's top edge it flips to
/// upper-inclusive so the grazing wall pass still finds its intervals.
pub(super) fn scan_row(region: &Region, y: f64, upper_inclusive: bool) -> Vec<(f64, f64)> {
    let mut xs: Vec<f64> = Vec::new();
    for l in region.loops() {
        let pts = l.points();
        let n = pts.len();
        for i in 0..n {
            let a = pts[i];
            let b = pts[(i + 1) % n];
            let (ylo, yhi) = if a.y <= b.y { (a.y, b.y) } else { (b.y, a.y) };
            let hit = if upper_inclusive {
                ylo < y && y <= yhi
            } else {
                ylo <= y && y < yhi
            };
            if hit {
                xs.push(a.x + (y - a.y) * (b.x - a.x) / (b.y - a.y));
            }
        }
    }
    xs.sort_by(f64::total_cmp);
    let mut out = Vec::new();
    let mut k = 0;
    while k + 1 < xs.len() {
        // A zero-width pair is a tangent vertex or the closing double
        // count of a vertex shared by two edges: nothing to cut.
        if xs[k + 1] - xs[k] > 1e-9 {
            out.push((xs[k], xs[k + 1]));
        }
        k += 2;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geo2d::Loop;

    fn rect(pts: [(f64, f64); 4]) -> Region {
        let l = Loop::new(pts.iter().map(|&(x, y)| Point2::new(x, y)).collect()).expect("loop");
        Region::new(vec![l]).expect("region")
    }

    fn budget(c: &Region, step: f64) -> Result<(), GenError> {
        let (lo, hi) = c.bounds().expect("bounds");
        ring_budget(c, lo, hi, step)
    }

    // #6069 boundary: a square of side s has inradius s / 2, so at a
    // 0.001 mm step s = 200 mm is exactly MAX_PASSES rings.
    #[test]
    fn the_ring_budget_holds_just_under_and_refuses_just_over() {
        let sq = |s: f64| rect([(0.0, 0.0), (s, 0.0), (s, s), (0.0, s)]);
        assert!(budget(&sq(199.998), 0.001).is_ok(), "99 999 rings is inside the budget");
        match budget(&sq(200.002), 0.001) {
            Err(GenError::Invalid(m)) => assert!(m.contains("stepover") && m.contains("passes"), "{m}"),
            other => panic!("100 001 rings was not refused by name: {other:?}"),
        }
    }

    // A 300 x 0.5 mm slot laid at 45 degrees: its box is ~212 mm square,
    // but its inradius is 0.25 mm - 250 rings at 0.001 mm, not 106 000.
    #[test]
    fn a_thin_diagonal_slot_is_not_refused_for_its_bounding_box() {
        let (c, s) = (std::f64::consts::FRAC_1_SQRT_2, 300.0);
        let w = 0.5;
        let slot = rect([(0.0, 0.0), (s * c, s * c), (s * c - w * c, s * c + w * c), (-w * c, w * c)]);
        assert!(budget(&slot, 0.001).is_ok(), "{:?}", budget(&slot, 0.001));
    }
}

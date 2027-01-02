//! The length of a contact on a stock that an operation cut (#8587, #9489): its
//! edges are in no list, so they are looked for on a lattice, and each end is then
//! read exactly. What this finds is there: no gap of air wider than half a film is
//! counted. What it does not find can be there: the caller says that the length is
//! not known when it finds nothing.
//! Provenance: our own design over the exact point reads of `stock_sim`; bisection
//! is textbook.

use crate::held_stock::{Range, TOL};

/// The steps of the lattice, mm: the second one is read only when the first one finds
/// a small contact, or none.
const STEPS: [f64; 2] = [0.25, 0.03125];
/// The step along a contact that was found, mm.
const CELL: f64 = TOL / 2.0;
/// So far inside each end of the width it is read too, mm: the end itself is no place to read.
const RIM: f64 = 1e-6;

/// Is there anything in `range`? An end that is no number, or an upper end that is not
/// over the lower one, leaves nothing to read.
pub(super) fn has_length(range: Range) -> bool {
    range.0.is_finite() && range.1.is_finite() && range.1 > range.0
}

/// The places of a lattice of `step` in `range`, with one just inside each end. An empty
/// range has none.
fn places(range: Range, step: f64) -> Vec<f64> {
    if !has_length(range) {
        return Vec::new();
    }
    let n = ((range.1 - range.0) / step).ceil().max(1.0) as usize;
    let mut out: Vec<f64> = (1..n).map(|k| range.0 + step * k as f64).collect();
    out.extend([range.0 + 0.5 * TOL, range.1 - 0.5 * TOL].map(|v| v.clamp(range.0, range.1)));
    out.sort_by(f64::total_cmp);
    out
}

/// The pieces of the contact in `range`, until they are `enough` together.
/// `stands(u, v)`: is there a contact at the place `u` along and `v` over the width?
pub(super) fn pieces(range: Range, over: Range, enough: f64, stands: impl Fn(f64, f64) -> bool) -> Vec<Range> {
    let mut out: Vec<Range> = Vec::new();
    // Over the width: the eighths first, and the lattice when they find nothing.
    for (step, wide) in [(STEPS[0], (over.1 - over.0) / 8.0), (STEPS[0], STEPS[0]), (STEPS[1], STEPS[0])] {
        let mut vs = places(over, wide.max(CELL));
        // The whole depth too: a corner is widest where the film ends, over 0.04 mm there.
        if has_length(over) {
            vs.extend([over.0 + RIM, over.1 - RIM].map(|v| v.clamp(over.0, over.1)));
        }
        let on = |u: f64| vs.iter().any(|&v| stands(u, v));
        out.clear();
        for u in places(range, step) {
            if out.iter().any(|r| r.0 <= u && u <= r.1) || !on(u) {
                continue;
            }
            // The places go up, so the piece before this one ends below it. The way back
            // stops there: a step over a hair of air does not count that piece again.
            let before = out.last().map_or(range.0, |r| r.1);
            out.push((end(&on, u, before, enough), end(&on, u, range.1, enough)));
            if sum(&out) > enough {
                return out;
            }
        }
    }
    out
}

/// The end of the contact that stands at `from`, on the way to `to`. Past `enough` it
/// is looked for no further.
fn end(on: &impl Fn(f64) -> bool, from: f64, to: f64, enough: f64) -> f64 {
    let side = if to < from { -1.0 } else { 1.0 };
    let (mut yes, mut no) = (from, None);
    while (to - yes) * side > 0.0 && (yes - from) * side <= enough {
        let next = yes + side * CELL.min((to - yes) * side);
        if !on(next) {
            no = Some(next);
            break;
        }
        yes = next;
    }
    let Some(mut no) = no else { return yes };
    for _ in 0..30 {
        let mid = 0.5 * (yes + no);
        if on(mid) { yes = mid } else { no = mid }
    }
    yes
}

/// The length of `pieces` together.
pub(super) fn sum(pieces: &[Range]) -> f64 {
    pieces.iter().map(|r| r.1 - r.0).sum()
}

/// The depth where the stock begins at one place, between `lo`, where it does not stand,
/// and `hi`; `None` when it does not stand at `hi`.
fn begins(deep: &impl Fn(f64) -> bool, lo: f64, hi: f64) -> Option<f64> {
    if !deep(hi) {
        return None;
    }
    if deep(lo) {
        return Some(lo);
    }
    let (mut no, mut yes) = (lo, hi);
    for _ in 0..12 {
        let mid = 0.5 * (no + yes);
        if deep(mid) { yes = mid } else { no = mid }
    }
    Some(yes)
}

/// The step along a surface that is followed, mm.
const STEP: f64 = 0.01;

/// The surface at the contact `piece`, `film` deep: each place, in order, with its depth
/// behind the face of the steel. `deep(u, d)`: is there stock at `u`, `d` mm behind it?
/// It is followed from its outermost point to each side as far as it goes on with no step,
/// for 4 mm, and until it is over 1.5 mm behind that point.
fn outline(piece: Range, film: f64, deep: &impl Fn(f64, f64) -> bool) -> Vec<Range> {
    /// A surface that goes back by more than this in one step has a step there, mm.
    const JUMP: f64 = 5.0 * STEP;
    if !has_length(piece) {
        return Vec::new();
    }
    let places = (0..=32).map(|k| piece.0 + (piece.1 - piece.0) * (f64::from(k) + 0.5) / 33.0);
    // A face that is read too far in has stock before it: back to where that begins.
    let air = |u: f64| (1..=20).map(|k| -JUMP * f64::from(k)).find(|&d| !deep(u, d)).unwrap_or(-JUMP);
    let first = places.filter_map(|u| Some((u, begins(&|d| deep(u, d), air(u), film)?))).min_by(|a, b| a.1.total_cmp(&b.1));
    let Some(first) = first else { return Vec::new() };
    let mut out = vec![first];
    for side in [-STEP, STEP] {
        let (mut u, mut d) = first;
        for _ in 0..400 {
            u += side;
            let Some(next) = begins(&|d| deep(u, d), d - JUMP, d + JUMP) else { break };
            if next - first.1 > 1.5 {
                break;
            }
            d = next;
            out.push((u, d));
        }
    }
    out.sort_by(|a, b| a.0.total_cmp(&b.0));
    out
}

/// Is the contact `piece`, `film` deep, the line of a round side or the corner of a body
/// that stands at an angle? Its width is then a number of the film and no length of a grip.
/// `deep` is that of [`outline`].
///
/// All is measured from the outermost point of the stock itself, so a face that is read a
/// part of a film too far in or out changes nothing. Two things make such a contact:
/// - it draws back: at a tenth of a film it has less than most of the width that it has at
///   a whole film. A flat face has the same width, with bevelled corners most of it;
/// - a wide body comes to the steel there: a round of over 1.0 mm, or a corner of a right
///   angle that is over 1.5 mm wide. A thin leg, also a round one, is a small rest.
///
/// A round of a model can have a flat at the steel, which does not draw back:
/// [`on_a_circle`] answers for it.
pub(super) fn draws_back(piece: Range, film: f64, deep: &impl Fn(f64, f64) -> bool) -> bool {
    let line = outline(piece, film, deep);
    is_line(&line) || on_a_circle(&line)
}

/// Does the surface `line` draw back from the steel, with a wide body behind it?
fn is_line(line: &[Range]) -> bool {
    /// The wide body: over `.1` mm wide at most `.0` mm behind the outermost point.
    const WIDE: [Range; 2] = [(0.45, 1.0), (1.0, 1.5)];
    /// A flat with bevelled corners has more than this share of its width at once.
    const MOST: f64 = 0.7;
    let first = line.iter().map(|p| p.1).fold(f64::INFINITY, f64::min);
    let wide = |to: f64| line.iter().filter(|p| p.1 - first <= to).count() as f64 * STEP;
    wide(0.1 * TOL) < MOST * wide(TOL) && WIDE.iter().any(|w| wide(w.0) > w.1)
}

/// Is the contact `piece` the line of a round side of any size, smooth or with flats? The
/// edge of a block is none. A round of a model can touch with a corner too: its sides go
/// back by 30 degrees at most (12 facets), and one side of a right angle by 45 or more.
pub(super) fn is_round(piece: Range, film: f64, deep: &impl Fn(f64, f64) -> bool) -> bool {
    /// So far to each side of the outermost point, mm, the surface is at most `.1` behind it.
    const BLUNT: Range = (0.5, 0.3);
    let line = outline(piece, film, deep);
    let Some(first) = line.iter().copied().min_by(|a, b| a.1.total_cmp(&b.1)) else { return false };
    let side = |to: f64| line.iter().any(|p| (p.0 - first.0 - to).abs() <= 0.6 * STEP && p.1 - first.1 <= BLUNT.1);
    on_a_circle(&line) || (is_line(&line) && side(BLUNT.0) && side(-BLUNT.0))
}

/// The part of the surface `line` that is at most a film behind its outermost point. Each end
/// is between two places of the line, where the surface goes through the film.
fn in_the_film(line: &[Range]) -> Range {
    let film = line.iter().map(|p| p.1).fold(f64::INFINITY, f64::min) + TOL;
    let end = |last: Option<usize>, next: Option<usize>| {
        let inside = last.and_then(|k| line.get(k))?;
        let through = next.and_then(|k| line.get(k)).filter(|o| o.1 > film).map_or(0.0, |o| (o.0 - inside.0) * (film - inside.1) / (o.1 - inside.1));
        Some(inside.0 + through)
    };
    let (lo, hi) = (line.iter().position(|p| p.1 <= film), line.iter().rposition(|p| p.1 <= film));
    end(lo, lo.and_then(|k| k.checked_sub(1))).zip(end(hi, hi.map(|k| k + 1))).unwrap_or((0.0, 0.0))
}

/// Does the surface `line` lie on one circle, of a round of any size from 2 mm on? The
/// contact is what stands at most a film behind its outermost point, wherever the steel is
/// read. It can be one flat: a flat of the width `w` stands `w * w / 8 r` inside its circle,
/// and no flat of a round stands further in. A leg with a wide body behind it is further
/// from each circle than that. A flat with a bevel at each side is a piece of a round only
/// when the surface turns there as in one of 12 facets or more.
fn on_a_circle(line: &[Range]) -> bool {
    /// The smallest circle, its radius in mm: that in the flats of a round of 2 mm with 12
    /// facets, `cos 15`. The circle that fits such a round is between its flats and corners.
    const LEAST: f64 = 0.9659;
    /// The rounding of a surface that is read, mm.
    const READ: f64 = 0.003;
    /// A flat of a round of 12 facets, in parts of its radius: `2 tan 15`.
    const FLAT: f64 = 0.536;
    /// What a film adds to the width of such a flat, mm: `2 * 0.02 / tan 30`.
    const FILM: f64 = 2.0 * TOL * 1.733;
    let at = in_the_film(line);
    if !has_length(at) {
        return false;
    }
    let (mid, w) = (0.5 * (at.0 + at.1), at.1 - at.0);
    // The flat at the steel and two more at each side of it, as far as the surface is followed.
    let side = (2.5 * w).clamp(0.5, 2.5);
    let near: Vec<Range> = line.iter().copied().filter(|p| (p.0 - mid).abs() <= side).map(|p| (p.0 - mid, p.1)).collect();
    let Some((u, d, r)) = circle(&near) else { return false };
    // So far to each side it is followed: a surface that ends sooner is that of a leg.
    let far = side.min(0.7 * r) - 2.0 * STEP;
    let goes_on = near.first().is_some_and(|p| p.0 <= -far) && near.last().is_some_and(|p| p.0 >= far);
    let off = near.iter().map(|p| ((p.0 - u).hypot(p.1 - d) - r).abs()).fold(0.0, f64::max);
    r >= LEAST && w <= FLAT * r + FILM && d > 0.0 && goes_on && off <= w * w / (8.0 * r) + READ
}

/// The circle through `points` with the least squares of its equation: the middle and the
/// radius. `None` for points on a straight line, or too few.
fn circle(points: &[Range]) -> Option<(f64, f64, f64)> {
    let n = points.len() as f64;
    if points.len() < 8 {
        return None;
    }
    let mean = |f: &dyn Fn(&Range) -> f64| points.iter().map(f).sum::<f64>() / n;
    let (mu, md) = (mean(&|p| p.0), mean(&|p| p.1));
    let of = |p: &Range| (p.0 - mu, p.1 - md, (p.0 - mu).powi(2) + (p.1 - md).powi(2));
    let (uu, dd, ud) = (mean(&|p| of(p).0.powi(2)), mean(&|p| of(p).1.powi(2)), mean(&|p| of(p).0 * of(p).1));
    let (uz, dz) = (mean(&|p| of(p).0 * of(p).2), mean(&|p| of(p).1 * of(p).2));
    let det = uu * dd - ud * ud;
    if !det.is_finite() || det <= 1e-12 {
        return None;
    }
    let (a, b) = (0.5 * (uz * dd - dz * ud) / det, 0.5 * (dz * uu - uz * ud) / det);
    let r = (a * a + b * b + uu + dd).sqrt();
    r.is_finite().then_some((a + mu, b + md, r))
}

#[cfg(test)]
mod tests {
    use super::{CELL, draws_back, is_round, pieces, sum};
    use crate::held_stock::Range;

    /// The material is `solid`, over the whole width.
    fn read(solid: &[Range], range: Range) -> Vec<Range> {
        pieces(range, (0.0, 1.0), 1.0, |u, _| solid.iter().any(|r| r.0 <= u && u <= r.1))
    }

    #[test]
    fn no_part_of_a_contact_counts_twice_at_any_place_and_any_gap() {
        for gap in [0.001, 0.004, 0.009, 0.011, 0.02, 0.1] {
            for k in 0..97 {
                let x = -3.0 + 0.0137 * f64::from(k);
                let solid = [(x, x + 0.3), (x + 0.3 + gap, x + 0.5 + gap), (x + 0.5 + 2.0 * gap, x + 0.7 + 2.0 * gap)];
                let found = read(&solid, (-5.0, 5.0));
                assert!(found.windows(2).all(|w| w[0].1 <= w[1].0), "{gap} {x}: {found:?}");
                // A step can go over air that is under one step wide, and over no more.
                let air = if gap < CELL { 2.0 * gap } else { 0.0 };
                let left = sum(&found);
                assert!(left > 0.7 - 1e-6 && left < 0.7 + air + 1e-6, "{gap} {x}: {left} {found:?}");
            }
        }
    }

    #[test]
    fn an_empty_range_or_one_with_no_number_has_no_contact() {
        let (inf, nan) = (f64::INFINITY, f64::NAN);
        for bad in [(1.0, 0.0), (0.0, 0.0), (nan, 1.0), (0.0, nan), (nan, nan), (inf, -inf), (-inf, inf), (0.0, inf)] {
            assert!(pieces(bad, (0.0, 1.0), 1.0, |_, _| true).is_empty(), "{bad:?}");
            assert!(pieces((0.0, 0.5), bad, 1.0, |_, _| true).is_empty(), "{bad:?}");
        }
        // Shorter than the film that each end keeps free: read, in its own ends.
        let hair = pieces((0.0, 1e-4), (0.0, 1.0), 1.0, |_, _| true);
        assert!((sum(&hair) - 1e-4).abs() < 1e-9, "{hair:?}");
    }

    /// The contact that the surface `back` (how far behind the steel it is at `u`) has in a
    /// film of 0.02 mm, where the face is read `off` mm too far in.
    fn line(back: impl Fn(f64) -> f64, off: f64) -> bool {
        let deep = |u: f64, d: f64| back(u) <= d + off;
        let on: Vec<f64> = (-3000..3000).map(|k| 0.001 * f64::from(k)).filter(|u| deep(*u, 0.01)).collect();
        draws_back((on[0], on[on.len() - 1]), 0.02, &deep)
    }

    fn round(d: f64) -> impl Fn(f64) -> f64 {
        move |u| if 2.0 * u.abs() > d { f64::INFINITY } else { 0.5 * d - (0.25 * d * d - u * u).sqrt() }
    }

    #[test]
    fn a_round_and_a_corner_draw_back_wherever_the_face_is_read() {
        for off in [-0.008, 0.0, 0.006, 0.012] {
            for d in [1.2, 3.0, 6.0, 18.0, 19.05, 22.0, 40.0] {
                assert!(line(round(d), off), "{d} {off}");
            }
            for deg in [2.0_f64, 5.0, 30.0, 45.0, 60.0, 88.0] {
                let lean = deg.to_radians().tan();
                assert!(line(|u| if u < 0.0 { -u * lean } else { u / lean }, off), "{deg} {off}");
            }
        }
    }

    /// How far behind its outermost point a round of `d` with `n` facets is, turned by
    /// `turn` of a facet. 0: a flat is at the steel.
    fn model(d: f64, n: u32, turn: f64) -> impl Fn(f64) -> f64 {
        let step = std::f64::consts::TAU / f64::from(n);
        let ring: Vec<(f64, f64)> = (0..n).map(|k| (step * (f64::from(k) + 0.5 + turn)).sin_cos()).map(|(x, y)| (0.5 * d * x, -0.5 * d * y)).collect();
        let low = ring.iter().map(|p| p.1).fold(f64::INFINITY, f64::min);
        move |u| {
            let sides = (0..ring.len()).map(|k| (ring[k], ring[(k + 1) % ring.len()]));
            let at = sides.filter(|(a, b)| (a.0 - u) * (b.0 - u) <= 0.0 && a.0 != b.0).map(|(a, b)| a.1 + (b.1 - a.1) * (u - a.0) / (b.0 - a.0));
            at.fold(f64::INFINITY, f64::min) - low
        }
    }

    #[test]
    fn a_round_model_draws_back_at_any_size_any_number_of_facets_and_any_turn() {
        let (mut read, mut wrong) = (0, Vec::new());
        for d in [3.0, 4.0, 5.0, 6.0, 8.0, 10.0, 12.7, 17.0, 20.0, 25.0, 40.0, 60.0] {
            for n in [12, 16, 20, 24, 30, 36, 48, 64, 72, 90, 128, 180, 360] {
                for turn in [0.0, 0.003, 0.02, 0.1, 0.23, 0.37, 0.5] {
                    let back = model(d, n, turn);
                    // Its lowest corner is beside the middle when it is turned.
                    let low = -0.5 * d * (std::f64::consts::TAU * (0.5 - turn) / f64::from(n)).sin();
                    let on = (-1500..1500).map(|k| low + 0.002 * f64::from(k)).filter(|u| back(*u) <= 0.02);
                    let ends = on.fold((f64::INFINITY, -f64::INFINITY), |e: Range, u| (e.0.min(u), e.1.max(u)));
                    // Over 1.0 mm is no small contact: nobody asks.
                    if ends.1 - ends.0 > 1.0 {
                        continue;
                    }
                    read += 1;
                    let deep = |u: f64, d: f64| back(u) <= d;
                    if !draws_back(ends, 0.02, &deep) || !is_round(ends, 0.02, &deep) {
                        wrong.push((d, n, turn));
                    }
                }
            }
        }
        assert!(read > 300 && wrong.is_empty(), "{} of {read}: {wrong:?}", wrong.len());
    }

    #[test]
    fn the_edge_of_a_block_is_no_round_side() {
        for deg in [2.0_f64, 5.0, 20.0, 45.0, 70.0, 88.0] {
            let lean = deg.to_radians().tan();
            let back = |u: f64| if u < 0.0 { -u * lean } else { u / lean };
            assert!(!is_round((-0.02 / lean, 0.02 * lean), 0.02, &|u, d| back(u) <= d), "{deg}");
        }
    }

    #[test]
    fn a_flat_or_a_thin_leg_does_not_draw_back() {
        for off in [-0.008, 0.0, 0.006, 0.012] {
            for half in [0.0127, 0.15, 0.48] {
                // Alone, with a wide body 0.03 and 0.3 mm behind it, and with bevelled corners.
                for body in [f64::INFINITY, 0.03, 0.06, 0.3] {
                    assert!(!line(|u| if u.abs() <= half { 0.0 } else { body }, off), "{half} {body} {off}");
                }
                if half > 0.1 {
                    assert!(!line(|u| (u.abs() - half).max(0.0), off), "{half} bevelled {off}");
                }
            }
            // The flat and the lean of its bevels: a round of 11 facets and fewer has such.
            for (wide, lean, go) in [(0.8325, 37.75_f64, 0.757), (0.7912, 43.6, 0.549), (0.8632, 47.23, 0.665), (0.8912, 52.0, 0.684)] {
                let back = |u: f64| if u.abs() > 0.5 * wide + go { f64::INFINITY } else { (u.abs() - 0.5 * wide).max(0.0) * lean.to_radians().tan() };
                assert!(!line(back, off), "{wide} with bevels at {lean} {off}");
            }
            for d in [0.3, 0.6, 0.9] {
                assert!(!line(round(d), off), "{d} {off}");
                let corner = d * std::f64::consts::FRAC_1_SQRT_2;
                assert!(!line(|u| if u.abs() > corner { f64::INFINITY } else { u.abs() }, off), "square {d} {off}");
            }
        }
    }
}

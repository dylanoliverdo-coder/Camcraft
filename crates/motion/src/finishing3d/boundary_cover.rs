//! The cover law of the 3D Finish boundary pass (#5591): the pass covers
//! the edge of the region that the raster lines cut, or the operation is
//! refused by name.
//!
//! - **The edge** is where the lines end, and the whole of the first and
//!   of the last line. An end of a line is its outermost piece end: a
//!   break inside a line (a step, a boss) is not an edge of the region.
//! - **Covered** means that a cut of the pass comes within one stepover
//!   (plus the finish tolerance) of the point. A line that starts farther
//!   from the pass meets more than its stepover there, which is the load
//!   that the pass exists to take away. The links between two pieces of
//!   the pass are not cuts.
//! - **After a clip.** The caller may clip the path to an area (area
//!   controls, picked faces, 'Do not touch'). [`BoundaryPlan`] keeps the
//!   pass and the lines in XY, so that the same law is asked again of what
//!   the clip leaves ([`BoundaryPlan::uncovered_within`]). There each end
//!   that the clip makes is an edge of the region too.
//!
//! Provenance: first principles - point to segment distance in the plane;
//! the law is this project's own answer to the review of #6683. No vendor
//! material consulted.

use crate::geo2d::Point2;

type Seg = (Point2, Point2);
type Poly = Vec<Point2>;
type RowSpans = (usize, f64, Vec<(f64, f64)>);

/// The boundary pass and the raster lines of one operation, in XY: the
/// pass's pieces, and the pieces of each line.
#[derive(Clone, Debug)]
pub struct BoundaryPlan {
    dir: (f64, f64),
    pass: Vec<Poly>,
    lines: Vec<Vec<Poly>>,
    step: f64,
    tol: f64,
}

impl BoundaryPlan {
    /// The plan of a raster along the unit direction `dir`, with the
    /// stepover `step` and the finish tolerance `tol`.
    pub(super) fn of<T>(dir: (f64, f64), pass: &[Vec<(Point2, T)>], lines: &[Vec<Vec<(Point2, T)>>], step: f64, tol: f64) -> Self {
        let xy = |run: &Vec<(Point2, T)>| run.iter().map(|s| s.0).collect::<Poly>();
        Self { dir, pass: pass.iter().map(xy).collect(), lines: lines.iter().map(|l| l.iter().map(xy).collect()).collect(), step, tol }
    }

    /// Why the pass does not cover the edge of the region that the lines
    /// cut, by name, or `None` when it does.
    pub(super) fn uncovered(&self) -> Option<String> {
        self.judge(&cut_segments(&self.pass), &self.lines, &[], false)
    }

    /// The same question after a clip. `keep` returns the pieces of the
    /// straight cut `a`-`b` that the clip leaves, in order, a piece that
    /// reaches `a` or `b` with that very point. The pass and the lines
    /// are cut by `keep`; each end that the clip makes on a line counts
    /// as an edge of the region. `None` when what is left of the pass
    /// covers what is left of the lines.
    pub fn uncovered_within(&self, keep: &dyn Fn(Point2, Point2) -> Vec<Seg>) -> Option<String> {
        let segs: Vec<Seg> =
            self.pass.iter().flat_map(|run| run.windows(2)).flat_map(|w| keep(w[0], w[1])).collect();
        let mut made: Vec<Point2> = Vec::new();
        let mut lines: Vec<Vec<Poly>> = Vec::with_capacity(self.lines.len());
        for line in &self.lines {
            let mut pieces: Vec<Poly> = Vec::new();
            for piece in line {
                let from = pieces.len();
                for w in piece.windows(2) {
                    for (a, b) in keep(w[0], w[1]) {
                        match pieces[from..].last_mut() {
                            Some(last) if last.last().is_some_and(|q| same(*q, a)) => last.push(b),
                            _ => pieces.push(vec![a, b]),
                        }
                    }
                }
                // An end that is not the piece's own end is one the clip made.
                let (first, last) = (piece.first(), piece.last());
                for kept in &pieces[from..] {
                    made.extend(kept.first().filter(|q| first.is_none_or(|f| !same(**q, *f))));
                    made.extend(kept.last().filter(|q| last.is_none_or(|l| !same(**q, *l))));
                }
            }
            lines.push(pieces);
        }
        self.judge(&segs, &lines, &made, true)
    }

    /// Total XY length of the unclipped boundary pass, and its last XY
    /// point (or kept length, last kept pass XY, first kept raster XY
    /// after `keep`).
    pub fn link_info(&self, keep: Option<&dyn Fn(Point2, Point2) -> Vec<Seg>>) -> Option<(f64, Point2, Point2)> {
        let segs: Vec<Seg> = match keep {
            Some(k) => self.pass.iter().flat_map(|run| run.windows(2)).flat_map(|w| k(w[0], w[1])).collect(),
            None => self.pass.iter().flat_map(|run| run.windows(2)).map(|w| (w[0], w[1])).collect(),
        };
        let last_pass = segs.last()?.1;
        let len = segs.iter().map(|(a, b)| (b.x - a.x).hypot(b.y - a.y)).sum();
        let first_raster = match keep {
            Some(k) => self
                .lines
                .iter()
                .flatten()
                .flat_map(|pc| pc.windows(2))
                .flat_map(|w| k(w[0], w[1]))
                .next()?
                .0,
            None => *self.lines.iter().flatten().flatten().next()?,
        };
        Some((len, last_pass, first_raster))
    }

    /// The `(u, v)` coordinates of `q`: `u` along the lines, `v` across.
    fn uv(&self, q: Point2) -> (f64, f64) {
        let (ux, uy) = self.dir;
        (q.x * ux + q.y * uy, q.y * ux - q.x * uy)
    }

    /// The law: each point of the edge of `lines` (outermost `u` ends of
    /// every line, and every sample or segment span not covered in `u` by
    /// lines on both sides in `v`), and each point of `made`, within one
    /// stepover of a cut in `segs`. Refuses explicitly if no raster line
    /// point survives.
    fn judge(&self, segs: &[Seg], lines: &[Vec<Poly>], made: &[Point2], clipped: bool) -> Option<String> {
        if segs.is_empty() {
            return Some(if clipped {
                "the 3D Finish boundary pass is cut away whole by the Boundary settings, the picked faces or a 'Do not \
                 touch' item - relax them, or turn the boundary pass off"
                    .into()
            } else {
                "the 3D Finish boundary pass found no ground to cut on the rectangle around the raster lines - turn \
                 the boundary pass off"
                    .into()
            });
        }
        let mut worst: Option<(f64, Point2)> = None;
        let mut see = |q: Point2| {
            let d = segs.iter().map(|&s| seg_dist(q, s)).fold(f64::INFINITY, f64::min);
            // `d > w` is false for a distance that is not a number, so
            // that one is taken as the worst by its own arm.
            if d.is_nan() || worst.is_none_or(|(w, _)| d > w) {
                worst = Some((d, q));
            }
        };
        let mut rows: Vec<RowSpans> = Vec::new();
        for (i, line) in lines.iter().enumerate() {
            let mut spans: Vec<(f64, f64)> = Vec::new();
            let mut v_sum = 0.0;
            let mut v_count = 0usize;
            for piece in line {
                for &q in piece {
                    let (u, v) = self.uv(q);
                    if !u.is_finite() || !v.is_finite() {
                        see(q);
                    } else {
                        v_sum += v;
                        v_count += 1;
                    }
                }
                for w in piece.windows(2) {
                    let (ua, _) = self.uv(w[0]);
                    let (ub, _) = self.uv(w[1]);
                    if ua.is_finite() && ub.is_finite() {
                        spans.push((ua.min(ub), ua.max(ub)));
                    }
                }
            }
            if v_count > 0 {
                merge_intervals(&mut spans);
                rows.push((i, v_sum / v_count as f64, spans));
            }
            // The two ends of the line: its piece ends lowest and highest in `u`.
            let ends = line.iter().flat_map(|run| [run.first(), run.last()]).flatten().map(|&q| (self.uv(q).0, q));
            extremes(ends).into_iter().flatten().for_each(&mut see);
        }
        rows.sort_by(|a, b| a.1.total_cmp(&b.1));
        let step_sample = (self.step * 0.2).clamp(0.05, 0.5);
        for (idx, &(i, v_row, _)) in rows.iter().enumerate() {
            let mut below: Vec<(f64, f64)> = rows[..idx]
                .iter()
                .filter(|r| r.1 < v_row - 1e-6)
                .flat_map(|r| r.2.iter().copied())
                .collect();
            let mut above: Vec<(f64, f64)> = rows[idx + 1..]
                .iter()
                .filter(|r| r.1 > v_row + 1e-6)
                .flat_map(|r| r.2.iter().copied())
                .collect();
            merge_intervals(&mut below);
            merge_intervals(&mut above);
            for piece in &lines[i] {
                for &q in piece {
                    let (uq, _) = self.uv(q);
                    if !uq.is_finite() || !covers_u(&below, uq) || !covers_u(&above, uq) {
                        see(q);
                    }
                }
                for w in piece.windows(2) {
                    let (ua, _) = self.uv(w[0]);
                    let (ub, _) = self.uv(w[1]);
                    if !ua.is_finite() || !ub.is_finite() {
                        see(w[0]);
                        see(w[1]);
                        continue;
                    }
                    let (u_lo, u_hi) = (ua.min(ub), ua.max(ub));
                    if u_hi - u_lo <= 1e-9 {
                        continue;
                    }
                    for cover in [&below, &above] {
                        for (x0, x1) in subtract_intervals(u_lo, u_hi, cover) {
                            let t0 = ((x0 - ua) / (ub - ua)).clamp(0.0, 1.0);
                            let t1 = ((x1 - ua) / (ub - ua)).clamp(0.0, 1.0);
                            let (p0, p1) = (lerp2(w[0], w[1], t0), lerp2(w[0], w[1], t1));
                            let len = (p1.x - p0.x).hypot(p1.y - p0.y);
                            let n = ((len / step_sample).ceil() as usize).clamp(2, 4096);
                            for s in 0..=n {
                                see(lerp2(p0, p1, s as f64 / n as f64));
                            }
                        }
                    }
                }
            }
        }
        made.iter().copied().for_each(&mut see);
        let limit = self.step + self.tol.max(1e-6);
        let Some((d, q)) = worst else {
            return Some(if clipped {
                "the 3D Finish boundary pass leaves no raster lines inside the Boundary settings, the picked faces or \
                 a 'Do not touch' item - relax them, or turn the boundary pass off"
                    .into()
            } else {
                "the 3D Finish boundary pass has no raster to run around: this model has no shallow ground for the \
                 Parallel lines - turn the boundary pass off"
                    .into()
            });
        };
        let step = self.step;
        (d.is_nan() || d > limit).then(|| {
            let (what, cause, fix) = if clipped {
                (
                    " that the Boundary settings, the picked faces or a 'Do not touch' item leave",
                    "the pass does not follow the edge that they make",
                    "relax them",
                )
            } else {
                (
                    "",
                    "the pass follows the rectangle around the raster lines, so the region needs straight sides along \
                     and across the raster direction",
                    "turn the direction to the sides of the region",
                )
            };
            format!(
                "the 3D Finish boundary pass does not cover the edge of the cut region{what}: the raster reaches \
                 ({:.3}, {:.3}), {d:.3} mm from the pass, more than one stepover ({step:.3} mm) - {cause}; {fix}, or \
                 turn the boundary pass off",
                q.x, q.y
            )
        })
    }
}

fn lerp2(a: Point2, b: Point2, t: f64) -> Point2 {
    Point2::new(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t)
}

fn merge_intervals(spans: &mut Vec<(f64, f64)>) {
    spans.sort_by(|a, b| a.0.total_cmp(&b.0).then_with(|| a.1.total_cmp(&b.1)));
    let mut out: Vec<(f64, f64)> = Vec::with_capacity(spans.len());
    for (lo, hi) in spans.drain(..) {
        match out.last_mut() {
            Some(last) if lo <= last.1 + 1e-6 => last.1 = last.1.max(hi),
            _ => out.push((lo, hi)),
        }
    }
    *spans = out;
}

fn covers_u(spans: &[(f64, f64)], u: f64) -> bool {
    spans.iter().any(|&(lo, hi)| lo - 1e-6 <= u && u <= hi + 1e-6)
}

fn subtract_intervals(u_lo: f64, u_hi: f64, cover: &[(f64, f64)]) -> Vec<(f64, f64)> {
    let mut out = Vec::new();
    let mut cur = u_lo;
    for &(c_lo, c_hi) in cover {
        if c_hi < cur - 1e-6 {
            continue;
        }
        if c_lo > u_hi + 1e-6 {
            break;
        }
        if c_lo > cur + 1e-6 {
            out.push((cur, c_lo.min(u_hi)));
        }
        cur = cur.max(c_hi);
        if cur >= u_hi - 1e-6 {
            return out;
        }
    }
    if cur < u_hi - 1e-6 || (out.is_empty() && cur == u_lo && cover.is_empty()) {
        out.push((cur, u_hi));
    }
    out
}

/// The same XY point, to the bit (the clip hands a kept end back as it got it).
fn same(a: Point2, b: Point2) -> bool {
    a.x == b.x && a.y == b.y
}

/// The XY distance from `q` to the segment `a`-`b`.
fn seg_dist(q: Point2, (a, b): Seg) -> f64 {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let l2 = dx * dx + dy * dy;
    let t = if l2 > 0.0 { (((q.x - a.x) * dx + (q.y - a.y) * dy) / l2).clamp(0.0, 1.0) } else { 0.0 };
    (q.x - (a.x + dx * t)).hypot(q.y - (a.y + dy * t))
}

/// The pass's cuts as XY segments, with the samples of one straight
/// stretch merged (a side is one line in XY, however finely marched).
/// The moves between two runs are links, not cuts, and are not here.
fn cut_segments(pass: &[Poly]) -> Vec<Seg> {
    let mut segs: Vec<Seg> = Vec::new();
    for run in pass {
        if run.len() < 2 {
            continue;
        }
        let mut pts = run.iter().copied();
        let Some(mut a) = pts.next() else { continue };
        let mut b = a;
        for q in pts {
            // `q` extends the stretch when it lies on its line, beyond `b`.
            let (dx, dy, ex, ey) = (b.x - a.x, b.y - a.y, q.x - b.x, q.y - b.y);
            let straight = (dx * ey - dy * ex).abs() <= 1e-9 * (dx.hypot(dy) * ex.hypot(ey)).max(1e-12);
            if !(straight && dx * ex + dy * ey >= 0.0) {
                if !same(a, b) {
                    segs.push((a, b));
                }
                a = b;
            }
            b = q;
        }
        if !same(a, b) {
            segs.push((a, b));
        }
    }
    segs
}

/// The lowest and the highest of `items` by their key, or `None` twice
/// for no item.
fn extremes<T: Copy>(items: impl Iterator<Item = (f64, T)>) -> [Option<T>; 2] {
    let mut lo: Option<(f64, T)> = None;
    let mut hi: Option<(f64, T)> = None;
    for (k, t) in items {
        if lo.is_none_or(|(m, _)| k < m) {
            lo = Some((k, t));
        }
        if hi.is_none_or(|(m, _)| k > m) {
            hi = Some((k, t));
        }
    }
    [lo.map(|e| e.1), hi.map(|e| e.1)]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cut_segments_skips_one_point_runs() {
        let segs = cut_segments(&[
            vec![Point2::new(1.0, 2.0)],
            vec![Point2::new(0.0, 0.0), Point2::new(5.0, 0.0)],
            vec![Point2::new(3.0, 3.0), Point2::new(3.0, 3.0)],
        ]);
        assert_eq!(segs, vec![(Point2::new(0.0, 0.0), Point2::new(5.0, 0.0))]);
    }
}

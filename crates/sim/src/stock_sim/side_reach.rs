//! Issue #9392: how far the metal of a body reaches in X and Y, also between two
//! grid lines.
//!
//! [`Body::holding_bounds`] reads each grid line at its centre. That is exact for a
//! level face. The top of a cusp, a ridge or a slope can stand between two lines.
//! Here each side is read at places that do not repeat with the grid. Where two
//! places beside each other do not agree, the read goes closer, until the metal
//! between them can stand at most 0.005 mm past the furthest read. What can stand
//! there counts as metal. A flank up to 4 mm on 1 mm is held; a level face
//! keeps its exact place. Reads that agree make a level face only where no cut that
//! can leave a flank comes near ([`Side::flanks`]): a ridge can stand between them.
//!
//! The cuts alone also limit what can stand between two places ([`Caps`]). No read goes
//! where that limit is not past a read that is done. So a face that a tool with a corner
//! radius cut level needs one read, whatever the form of its passes, and it keeps its
//! exact place. The ridges of a finish along the side are the same at each place of it, so wide
//! strips are asked for that limit first. All work on one side has a limit (`side_search::WORK`). After it, all that is not
//! read counts as metal, up to the limit that the cuts give there.
//!
//! Metal can also stand further out behind a pocket or a slot. Where a cut is not
//! open to the side, a read looks from the blank inward ([`Side::looks`]).
//!
//! A read that ends inside the last column goes on for one cell ([`Side::low`]):
//! cut off at the column, three slopes there read as one level face. A rib with
//! upright walls can stand between two places that agree. So there is one more read
//! between two walls of the cuts that stand close together, and one on each side of
//! each wall ([`Side::at_walls`]). With an upright wall between two reads, a flank
//! could rise over all of the space between them, and not over half of it.
//! Metal thinner than [`Body::FILM`] along the ray is a film here too: where a ray
//! crosses a sharp ridge, the last 0.01 mm times its slope do not count.
//!
//! A place is read to less than [`COARSE`] only, always on the outer side. Only
//! a level side takes the last digits, at the end. The rays run along the grooves
//! that they come near to, so they are read with [`History::coarse_spans`].
//!
//! The search itself is in `side_search`.
//!
//! Provenance: branch and bound over a function with a bounded slope (Piyavskii,
//! 1972; Shubert, 1972), on the body's own exact ray reads.

use std::cell::Cell;

use super::carry::Body;
use super::carry_history::History;
use super::side_cap::Caps;
use crate::geometry::Point3;

/// One read ends less than this past the metal, mm.
const COARSE: f64 = 0.001;
/// The shortest piece of a ray that is read, mm. Shorter pieces stay metal. Two of
/// them are shorter than a film, so the ends of a cut do not count as metal.
const SHORT: f64 = 0.4 * Body::FILM;
/// A read stays this far inside the blank, mm.
const INSIDE: f64 = 2e-6;

/// The middle of two places; `None` where no number stands between them. Far from the origin
/// two numbers beside each other are further apart than the closest read (0.0001 mm at
/// 1e12 mm), and a search that halves would not end.
pub(super) fn middle(from: f64, to: f64) -> Option<f64> {
    let mid = 0.5 * (from + to);
    (mid > from && mid < to).then_some(mid)
}

/// One side of the blank. All distances are along the outward direction.
pub(super) struct Side<'a> {
    pub(super) history: &'a History,
    pub(super) along_x: bool,
    pub(super) sign: f64,
    /// The outermost column centre with metal, and the side of the blank.
    pub(super) inner: f64,
    /// One cell inside `inner`. Between two reads that end here, no metal of a
    /// flank up to 4 mm on 1 mm comes out to `inner`.
    pub(super) low: f64,
    pub(super) rim: f64,
    pub(super) half: f64,
    /// The last step of a read.
    pub(super) step: f64,
    /// The places along the side where a cut can leave a flank, joined and in order.
    flanks: Vec<(f64, f64)>,
    /// Intervals along the side where cuts can exceed `side_search::STEEP`.
    steep_cuts: Vec<(f64, f64, super::side_cross::SteepKind)>,
    /// What the cuts alone leave.
    pub(super) caps: Caps,
    /// The steps of work that are done.
    pub(super) work: Cell<usize>,
    /// Where a read looks for metal, from the blank inward to `low`.
    looks: Vec<f64>,
}

impl Side<'_> {
    /// Find `flanks` and `looks`.
    fn survey(mut self) -> Self {
        let (out, at) = if self.along_x { (0, 1) } else { (1, 0) };
        let h = self.history;
        for cut in &h.cuts {
            let r = cut.reach();
            // A cut that ends further in than each read leaves nothing out here.
            let outermost = if self.sign > 0.0 { r[2 * out + 1] } else { -r[2 * out] };
            if outermost >= self.low {
                self.flanks.extend(cut.flanks(at));
                if let Some(kind) = super::side_cross::cut_steep(cut, self.along_x, self.sign) {
                    let (a0, a1) = (r[2 * at], r[2 * at + 1]);
                    if let Some(last) = self.steep_cuts.last_mut()
                        && last.2 == kind
                        && a0 <= last.1 + 1e-6
                        && a1 >= last.0 - 1e-6
                    {
                        last.0 = last.0.min(a0);
                        last.1 = last.1.max(a1);
                    } else {
                        self.steep_cuts.push((a0, a1, kind));
                    }
                }
            }
        }
        if h.mesh.is_some() {
            self.flanks.push((f64::NEG_INFINITY, f64::INFINITY));
        }
        self.flanks.sort_by(|a, b| a.0.total_cmp(&b.0));
        self.flanks.dedup_by(|b, a| {
            let joined = b.0 <= a.1;
            if joined {
                a.1 = a.1.max(b.1);
            }
            joined
        });
        // Below metal there is only metal where each cut is open to this side.
        let open = h.cuts.iter().all(|c| c.open_to(out, self.sign)) && h.clips.iter().all(|c| c.frame.open_to(out, self.sign));
        if !open || h.mesh.is_some() || h.cylinder.is_some() || h.laid.is_some() {
            let mut walls: Vec<f64> = h.cuts.iter().flat_map(|c| c.walls(out)).map(|w| w * self.sign).collect();
            walls.retain(|w| *w > self.low && *w < self.rim);
            walls.extend([self.low, self.rim]);
            walls.sort_by(f64::total_cmp);
            // A wall of metal thinner than the steps stands between two walls of the cuts.
            self.looks = walls.windows(2).map(|w| 0.5 * (w[0] + w[1])).collect();
            let steps = ((self.rim - self.low) / self.half).ceil().max(0.0) as usize;
            self.looks.extend((1..steps).map(|k| self.low + self.half * k as f64));
            self.looks.retain(|p| *p > self.low && *p < self.rim - INSIDE);
            self.looks.sort_by(|a, b| b.total_cmp(a));
            self.looks.dedup_by(|b, a| *a - *b < Body::FILM);
        }
        self.looks.push(self.low);
        self
    }

    /// Can metal with a flank stand between the two places?
    pub(super) fn flank_in(&self, (from, to): (f64, f64)) -> bool {
        let next = self.flanks.partition_point(|f| f.1 < from);
        self.flanks.get(next).is_some_and(|f| f.0 <= to)
    }

    /// Maximum outward flank slope that any cut touching `[from, to]` can leave below `cap` (#9670).
    pub(super) fn steep_in(&self, (from, to): (f64, f64), cap: f64) -> f64 {
        use super::side_cross::SteepKind;
        let mut steep = super::side_search::STEEP;
        for &(a, b, kind) in &self.steep_cuts {
            if a <= to && b >= from {
                match kind {
                    SteepKind::Fixed(s) => steep = steep.max(s),
                    SteepKind::Round { cr, floor } => {
                        let h = (cap - floor).clamp(0.0, cr);
                        if h > 0.75 * cr {
                            let y = (cr - h).max(0.03 * cr);
                            let slope = ((2.0 * cr * h - h * h).max(0.0).sqrt() / y).min(32.0);
                            steep = steep.max(slope);
                        }
                    }
                }
            }
        }
        steep
    }

    /// Does metal stand `out` along the side, at the place `at`? A ray that cannot
    /// be read counts as metal.
    pub(super) fn has(&self, at: f64, out: f64) -> bool {
        let (x, y) = if self.along_x { (out * self.sign, at) } else { (at, out * self.sign) };
        self.history.coarse_spans(x, y, SHORT, &self.work).map_or(true, |s| s.iter().any(|(lo, hi)| hi - lo > Body::FILM))
    }

    /// The first air past the metal, between `metal` and `air`, to `close`.
    pub(super) fn between(&self, at: f64, (mut metal, mut air): (f64, f64), close: f64) -> f64 {
        while air - metal > close {
            let Some(mid) = middle(metal, air) else { break };
            if self.has(at, mid) { metal = mid } else { air = mid }
        }
        air
    }

    /// The first step past the metal, between `metal` and `air`. All reads end on the
    /// same steps from `low`, so a level face gives one number.
    fn settle(&self, at: f64, (metal, air): (f64, f64)) -> f64 {
        let place = |k: f64| self.low + k * self.step;
        let (mut below, mut above) = (((metal - self.low) / self.step).floor(), ((air - self.low) / self.step).ceil());
        while above - below > 1.0 {
            let mid = (0.5 * (below + above)).floor();
            if mid <= below || mid >= above {
                // Steps that no number can count: the read ends at the air.
                return place(above).max(air).min(self.rim);
            }
            let stands = place(mid) <= metal || place(mid) < air && self.has(at, place(mid));
            if stands { below = mid } else { above = mid }
        }
        place(above).min(self.rim)
    }

    /// How far out the metal stands at the place `at`; `low` where it ends before.
    /// `guess`: the read beside it.
    pub(super) fn read(&self, at: f64, guess: f64) -> f64 {
        if self.has(at, self.rim - INSIDE) {
            return self.rim;
        }
        let mut air = self.rim;
        let mut guess = Some(guess).filter(|g| *g > self.low && *g < self.rim);
        for &look in &self.looks {
            if let Some(g) = guess.take_if(|g| *g > look) {
                if self.has(at, g) {
                    return self.settle(at, (g, air));
                }
                if self.has(at, g - self.step) {
                    return g;
                }
                air = g;
            }
            if self.has(at, look) {
                return self.settle(at, (look, air));
            }
            air = look;
        }
        self.low
    }
}

#[cfg(test)]
thread_local! {
    /// How many sides were searched, for the pin of #9670.
    pub(super) static SEARCHES: Cell<usize> = const { Cell::new(0) };
}

impl Body {
    /// The metal on the line at (`x`, `y`): the exact read, and where that is refused the
    /// coarse one. The coarse read holds all the metal: a piece that it cannot settle stays
    /// in it. `left`: the work that the caller can still spend on refused lines, as pieces of
    /// rays. The two reads of a refused line are taken from it, and the line that comes to its
    /// end is finished. After that, a refused line gets no second read.
    ///
    /// # Errors
    /// A line that both reads refuse, or that the exact read refuses with no work left: it
    /// counts as metal.
    pub fn settled_spans_at(&self, x: f64, y: f64, left: &Cell<usize>) -> Result<Vec<(f64, f64)>, String> {
        let Some(history) = self.dex.history.as_ref().filter(|h| h.record) else { return self.continuous_spans_at(x, y) };
        let work = Cell::new(0);
        let exact = history.coarse_spans(x, y, 0.0, &work);
        if exact.is_ok() || left.get() == 0 {
            return exact;
        }
        let read = history.coarse_spans(x, y, SHORT, &work);
        left.set(left.get().saturating_sub(work.get()));
        read
    }

    /// The box that holds the metal in X and Y, also where it stands between two grid
    /// lines, for a body that keeps the exact record of its cuts. `None` for each
    /// other body, and where only films stand. The heights are those of the columns.
    #[must_use]
    pub fn side_reach(&self) -> Option<(Point3, Point3)> {
        self.side_reach_inner(true).map(|(side, _)| side)
    }

    /// The exact ray-measured extents without the `+CLOSE` gap envelope (#9670).
    pub(super) fn side_reach_solid(&self) -> Option<(Point3, Point3)> {
        self.side_reach_inner(false).map(|(side, _)| side)
    }

    /// The same, with the most steps of work and floors that one of the four sides read.
    #[cfg(test)]
    pub(super) fn side_reach_counted(&self) -> Option<((Point3, Point3), (usize, usize))> {
        self.side_reach_inner(true)
    }

    fn side_reach_inner(&self, with_margin: bool) -> Option<((Point3, Point3), (usize, usize))> {
        let history = self.dex.history.as_ref().filter(|h| h.record)?;
        let (b0, b1) = self.continuous_bounds()?;
        let d = &self.dex;
        let stands = |k: usize| !self.empty_at(k) && d.top_at(k) - self.floor_at(k) > Self::FILM;
        let far = f64::INFINITY;
        let (mut lo, mut hi) = (Point3::new(far, far, far), Point3::new(-far, -far, -far));
        for k in (0..d.nx * d.ny).filter(|&k| stands(k)) {
            let c = d.center(k % d.nx, k / d.nx);
            lo = Point3::new(lo.x.min(c.x), lo.y.min(c.y), lo.z.min(self.floor_at(k)));
            hi = Point3::new(hi.x.max(c.x), hi.y.max(c.y), hi.z.max(d.top_at(k)));
        }
        let finite = [b0.x, b0.y, b1.x, b1.y, lo.x, lo.y, hi.x, hi.y, d.cell].iter().all(|v| v.is_finite());
        if !finite || d.cell <= 0.0 || b1.x - b0.x <= 2.0 * INSIDE || b1.y - b0.y <= 2.0 * INSIDE {
            return None;
        }
        let half = 0.5 * d.cell;
        let step = half / (half / COARSE).log2().ceil().max(0.0).exp2();
        let most = Cell::new((0, 0));
        let side = |along_x: bool, sign: f64, inner: f64, rim: f64| {
            let (from, to) = if along_x { (b0.y, b1.y) } else { (b0.x, b1.x) };
            // A column centre can stand past the blank by its rounding.
            let (rim, inner) = (rim * sign, (inner * sign).min(rim * sign));
            // Not past the other side of a thin blank: there is no metal to stand on.
            let other = if along_x { b0.x + b1.x } else { b0.y + b1.y } * sign - rim;
            let low = (inner - d.cell).max(other + INSIDE).min(inner);
            let start = [f64::from(u8::from(along_x)), sign, inner, low, rim, half, step, from, to, b0.z, b1.z];
            let ((solid, reach), spent) = history.reach_cache.side(history, start, || {
                #[cfg(test)]
                SEARCHES.with(|n| n.set(n.get() + 1));
                let side = Side { history, along_x, sign, inner, low, rim, half, step, flanks: Vec::new(), steep_cuts: Vec::new(), caps: Caps::new(history, along_x, sign, (from, to), (b0.z, b1.z)), work: Cell::new(0), looks: Vec::new() }.survey();
                let both = side.reach_both((from + INSIDE, to - INSIDE));
                (both, (side.work.get(), side.caps.read()))
            });
            let (work, floors) = most.get();
            most.set((work.max(spent.0), floors.max(spent.1)));
            sign * if with_margin { reach } else { solid }
        };
        let sides = (
            Point3::new(side(true, -1.0, lo.x, b0.x), side(false, -1.0, lo.y, b0.y), lo.z),
            Point3::new(side(true, 1.0, hi.x, b1.x), side(false, 1.0, hi.y, b1.y), hi.z),
        );
        Some((sides, most.get()))
    }
}

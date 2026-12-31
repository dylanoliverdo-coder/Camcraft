//! Issue #9392: the search of [`Body::side_reach`]: where the next read of a side goes,
//! and when what is between two reads needs none.
//!
//! Provenance: branch and bound over a function with a bounded slope (Piyavskii,
//! 1972; Shubert, 1972).

use super::side_reach::{Side, middle};

/// The places of the reads in each cell. No pitch down to a quarter of a cell has
/// the same height at the three.
const PLACES: [f64; 3] = [0.0, 0.31, 0.64];
/// The steepest flank between two reads: 4 mm on 1 mm (76 degrees).
pub(super) const STEEP: f64 = 4.0;
/// What can stand between two reads past the furthest one, mm.
const CLOSE: f64 = 0.005;
/// How close a level face is brought, mm.
const FACE_EPS: f64 = 1e-6;
/// How far beside an upright wall it is read, mm. What the two reads can miss there,
/// `STEEP * BESIDE`, is less than [`CLOSE`].
const BESIDE: f64 = 0.001;
/// The most steps of work for the reads of one side: pieces of rays. After them, the
/// open gaps count as metal.
const WORK: usize = 4_000_000;
/// A gap with more places beside walls than this is halved first: the cuts can show that
/// no metal stands out in a half.
const PLACED: usize = 8;
/// The narrowest strip that the cuts alone are asked about before the reads, in cells.
const STRIP_CELLS: f64 = 8.0;
/// What the cuts can leave past the read in such a strip, mm: a read ends up to 0.001 mm
/// past the metal, and the two together stay under [`CLOSE`].
const STRIP_CLOSE: f64 = 0.0025;
/// A gap that is not wider than this is not halved for its walls, mm.
const NARROW: f64 = 0.01;

#[cfg(test)]
#[path = "side_reach_tests.rs"]
mod tests;
#[cfg(test)]
#[path = "side_reach_9670_tests.rs"]
mod tests_9670;

/// Two reads beside each other on a side: the places, and how far out the metal
/// stands there. `level`: a third read beside them agrees, and no flank can stand there.
#[derive(Clone, Copy)]
struct Gap {
    at: (f64, f64),
    out: (f64, f64),
    level: bool,
    /// The steepest flank of the cuts that come into this gap ([`Side::steep_in`]).
    steep: f64,
    /// Nothing between the two reads stands further out than this.
    cap: f64,
    /// Not read, or not read beside its walls: anything up to `cap` can stand there.
    blind: bool,
}

impl Gap {
    fn agrees(&self) -> bool {
        (self.out.0 - self.out.1).abs() < 1e-9
    }

    /// The furthest that the metal between the two reads can stand; for a level one,
    /// no more than the reads themselves. It is right where no upright wall stands
    /// between them: metal there has a flank on its two sides.
    fn most(&self) -> f64 {
        if self.blind {
            self.cap
        } else if self.level {
            f64::NEG_INFINITY
        } else {
            let ridge = self.out.0.max(self.out.1) + 0.5 * self.steep * (self.at.1 - self.at.0);
            ridge.min(self.cap)
        }
    }

    /// The two parts of the gap at a read between its ends.
    fn parts(&self, at: f64, out: f64, level: bool, side: &Side<'_>) -> [Self; 2] {
        let part = |at: (f64, f64), out| Self { at, out, level, steep: side.steep_in(at, self.cap), cap: self.cap, blind: false };
        [part((self.at.0, at), (self.out.0, out)), part((at, self.at.1), (out, self.out.1))]
    }
}

impl Side<'_> {
    fn spent(&self) -> bool {
        self.work.get() >= WORK
    }

    /// A place on each side of each wall of the cuts. And a place between each two
    /// walls that stand closer together than the reads of a cell: a rib there can miss
    /// them all. No place is on a wall: beside such a read, a flank could rise over all
    /// of the gap.
    ///
    /// The second list has the strips where thin metal is not known (`side_feature`).
    fn at_walls(&self, (from, to): (f64, f64)) -> (Vec<f64>, Vec<(f64, f64)>) {
        let axis = usize::from(self.along_x);
        let mut walls: Vec<f64> = self.history.cuts.iter().flat_map(|c| c.walls(axis)).collect();
        walls.retain(|w| *w > from && *w < to);
        walls.sort_by(f64::total_cmp);
        let mut places: Vec<f64> = Vec::new();
        for w in walls.windows(2) {
            let wide = w[1] - w[0];
            if wide > 0.002 && wide < 2.0 * self.half {
                places.push(0.5 * (w[0] + w[1]));
            }
        }
        places.extend(walls.iter().flat_map(|w| [w - BESIDE, w + BESIDE]).filter(|p| *p > from && *p < to));
        let cell = 2.0 * self.half;
        let (thin, blind) = super::side_cross::side_crossings(&self.history.thin(cell), self.along_x, self.low, self.sign, (from, to), cell);
        places.extend(thin);
        places.sort_by(f64::total_cmp);
        // Each level of a pocket gives the same wall again.
        places.dedup_by(|b, a| *b - *a < 0.1 * BESIDE);
        (places, blind)
    }

    /// `gaps` with one more read at each of `places`. Such a read can be very close
    /// to another one, so it never makes a gap level; it can only end a level one. A
    /// gap with many places is halved first, and a half where the cuts leave nothing
    /// past `best` is not read. What such a half can hold goes to `left`.
    fn split(&self, gaps: Vec<Gap>, places: &[f64], best: &mut f64, left: &mut f64, reads: &mut Vec<(f64, f64)>) -> Vec<Gap> {
        let mut out = Vec::with_capacity(gaps.len() + places.len());
        let mut open = gaps;
        open.reverse();
        while let Some(mut gap) = open.pop() {
            if gap.cap <= *best {
                *left = left.max(gap.cap);
                continue;
            }
            let inside = &places[places.partition_point(|p| *p <= gap.at.0)..places.partition_point(|p| *p < gap.at.1)];
            let many = inside.len() > PLACED && gap.at.1 - gap.at.0 > NARROW;
            // Halved beside a wall, never on one.
            let half = inside.len() / 2;
            for &at in if many { &inside[half..=half] } else { inside } {
                if self.spent() {
                    gap.blind = true;
                    break;
                }
                let read = self.read(at, gap.out.0.max(gap.out.1));
                reads.push((at, read));
                *best = best.max(read);
                let level = gap.level && (read - gap.out.0).abs() < 1e-9;
                let [mut done, rest] = gap.parts(at, read, level, self);
                gap = rest;
                if many {
                    done.cap = done.cap.min(self.caps.cap(done.at, *best));
                    gap.cap = gap.cap.min(self.caps.cap(gap.at, *best));
                    open.push(gap);
                    open.push(done);
                    break;
                }
                out.push(done);
            }
            if !many || gap.blind {
                out.push(gap);
            }
        }
        out
    }

    /// The strips of the side where the cuts alone leave no more than [`STRIP_CLOSE`] past
    /// `best`, each with the limit there: the widest first. No place in them needs a read. A ray
    /// across the ridges of a finish meets each pass, so one read there can cost as much as
    /// all these strips.
    fn strips(&self, whole: (f64, f64), best: f64) -> Vec<((f64, f64), f64)> {
        let (mut done, mut open) = (Vec::new(), vec![whole]);
        while let Some(at) = open.pop() {
            let cap = self.caps.wide(at, best + STRIP_CLOSE);
            if cap <= best + STRIP_CLOSE {
                done.push((at, cap));
            } else if at.1 - at.0 >= 2.0 * STRIP_CELLS * 2.0 * self.half
                && let Some(mid) = middle(at.0, at.1)
            {
                open.extend([(at.0, mid), (mid, at.1)]);
            }
        }
        done
    }

    /// `(exact_solid, conservative_reach)` between `from` and `to` (#9670).
    pub(super) fn reach_both(&self, (from, to): (f64, f64)) -> (f64, f64) {
        let cell = 2.0 * self.half;
        let cells = ((to - from) / cell).ceil().max(1.0) as usize;
        let places = (0..cells).flat_map(|i| PLACES.map(|p| from + (i as f64 + p) * cell)).filter(|&at| at < to);
        let places: Vec<f64> = places.chain([to]).collect();
        let (mut reads, mut last): (Vec<(f64, f64)>, f64) = (Vec::new(), self.low);
        // What can stand in the gaps that need no closer read.
        let (mut best, mut left) = (self.inner, f64::NEG_INFINITY);
        let mut open: Vec<Gap> = Vec::new();
        // What stands in the middle says what limit is worth a search: one read, and what the
        // cuts leave there, because a ray across many ridges can spend its budget. It is no
        // part of the answer: a read can end a little past the metal.
        let strips = middle(from, to).map_or_else(Vec::new, |at| {
            let section = self.caps.cap((at, at), best);
            let stands = self.read(at, section).min(section);
            if stands < self.rim { self.strips((from, to), stands.max(best)) } else { Vec::new() }
        });
        left = strips.iter().map(|s| s.1).fold(left, f64::max);
        for at in places.windows(2).map(|w| (w[0], w[1])) {
            if strips.iter().any(|(s, _)| s.0 <= at.0 && s.1 >= at.1) {
                continue;
            }
            let cap = self.caps.cap(at, best);
            if cap <= best {
                left = left.max(cap);
                continue;
            }
            if self.spent() {
                open.push(Gap { at, out: (self.low, self.low), level: false, steep: self.steep_in(at, cap), cap, blind: true });
                continue;
            }
            for place in [at.0, at.1] {
                if reads.last().is_none_or(|r| r.0 < place) {
                    last = self.read(place, last);
                    reads.push((place, last));
                    best = best.max(last);
                }
            }
            // Metal at the rim of the blank is the answer (#10188): nothing stands further out, and
            // `best` never gets smaller. The places beside the walls would need the search for
            // thin metal, which reads all cuts.
            if best >= self.rim {
                return (self.rim, self.rim);
            }
            let before = reads.len().checked_sub(2).map_or(last, |k| reads[k].1);
            open.push(Gap { at, out: (before, last), level: false, steep: self.steep_in(at, cap), cap, blind: false });
        }
        // Three reads beside each other that agree.
        let beside = |a: Option<&Gap>, b: Option<&Gap>| a.zip(b).is_some_and(|(a, b)| a.at.1 == b.at.0 && a.agrees() && b.agrees() && !a.blind && !b.blind);
        let agree: Vec<bool> = (0..open.len()).map(|i| i > 0 && beside(open.get(i - 1), open.get(i)) || beside(open.get(i), open.get(i + 1))).collect();
        for (gap, agree) in open.iter_mut().zip(agree) {
            gap.level = agree && !self.flank_in(gap.at);
        }
        // A read is the side for sure where nothing can stand past it.
        let mut level_at = open.iter().filter(|g| g.level || g.cap <= g.out.0.max(g.out.1)).map(|g| g.out.0.max(g.out.1)).fold(f64::NEG_INFINITY, f64::max);
        // The places beside the walls are for the open gaps only.
        if !open.is_empty() {
            let (walls, blind) = self.at_walls((from, to));
            open = self.split(open, &walls, &mut best, &mut left, &mut reads);
            for gap in open.iter_mut().filter(|g| blind.iter().any(|b| b.0 <= g.at.1 && b.1 >= g.at.0)) {
                gap.blind = true;
            }
        }
        while best < self.rim {
            open.retain(|g| {
                let more = g.most() > best + CLOSE;
                if !more {
                    left = left.max(g.most());
                }
                more
            });
            if open.is_empty() {
                break;
            }
            let mut closer = Vec::with_capacity(open.len() * 2);
            for g in open {
                // Another read can have gone past it.
                if g.most() <= best + CLOSE {
                    closer.push(g);
                    continue;
                }
                let Some(mid) = middle(g.at.0, g.at.1) else {
                    // No place for a closer read: all that can stand there counts.
                    left = left.max(g.most());
                    continue;
                };
                if g.blind || self.spent() {
                    // No more reads: the cuts alone can still give a closer limit.
                    let most = g.most();
                    if most.is_finite() && g.at.1 - g.at.0 > NARROW {
                        let half = |at| Gap { at, blind: true, cap: most.min(self.caps.cap(at, best + CLOSE)), ..g };
                        closer.extend([half((g.at.0, mid)), half((mid, g.at.1))]);
                    } else {
                        left = left.max(most);
                    }
                    continue;
                }
                let out = self.read(mid, g.out.0.max(g.out.1));
                best = best.max(out);
                reads.push((mid, out));
                let mut two = g.parts(mid, out, false, self);
                if two.iter().all(Gap::agrees) && !self.flank_in(g.at) {
                    two.iter_mut().for_each(|t| t.level = true);
                    level_at = level_at.max(out);
                } else {
                    for t in two.iter_mut().filter(|t| t.most() > best + CLOSE) {
                        t.cap = t.cap.min(self.caps.cap(t.at, best + CLOSE));
                        t.steep = self.steep_in(t.at, t.cap);
                    }
                }
                closer.extend(two);
            }
            open = closer;
        }
        if best >= self.rim {
            return (self.rim, self.rim);
        }
        let furthest = if level_at < best { best } else { self.exact(best, &reads) };
        let exact_solid = if level_at >= best {
            furthest
        } else if let Some(&(at, read)) = reads.iter().max_by(|a, b| a.1.total_cmp(&b.1))
            && read > self.inner
        {
            let lo = (read - self.step + FACE_EPS).max(self.low).min(read);
            if self.has(at, lo) { self.between(at, (lo, read), FACE_EPS) } else { lo }
        } else {
            self.inner
        };
        let reach = open.iter().map(Gap::most).fold(furthest.max(left), f64::max).min(self.rim);
        (exact_solid.max(self.inner).min(self.rim), reach)
    }

    /// The exact place of a level side whose reads end at `best`.
    fn exact(&self, best: f64, reads: &[(f64, f64)]) -> f64 {
        let mut side = best - self.step + FACE_EPS;
        for (at, _) in reads.iter().filter(|r| r.1 >= best) {
            if self.has(*at, side) {
                side = self.between(*at, (side, best), FACE_EPS);
            }
        }
        side
    }
}

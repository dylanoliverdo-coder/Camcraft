//! #7121: the planes of law (c), in their order. The exact section of each plane is the slow part, and it reads only the
//! facets, so the sections of the planes ahead are cut on several threads (scoped threads of the standard library; no vendor
//! material consulted). The law reads them in the old order, so no finding moves.

use std::rc::Rc;

use super::Rest;
use crate::geo2d::{Point2, Region};
use crate::geometry::Triangle;
use crate::geometry::slice::material_above_of;
use crate::verify::laws::boundary_samples;
use crate::verify::slice_index::IndexedSlice;
use crate::verify::types::VerifyContext;

/// The most threads that cut sections.
const MOST_THREADS: usize = 8;
/// The planes of one thread in a batch: a stop waits for one batch at most.
const PER_THREAD: usize = 4;

/// A section that was cut ahead: `None` where the plane cannot be sectioned.
type Ahead = Option<Option<Region>>;

#[cfg(test)]
thread_local! {
    /// The threads of this thread's scans; 0: as many as the host gives. The tests set it.
    pub(in crate::verify) static THREADS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    /// The sections that other threads cut for this one.
    pub(in crate::verify) static CUT_AHEAD: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

fn threads() -> usize {
    #[cfg(test)]
    {
        let set = THREADS.with(std::cell::Cell::get);
        if set > 0 {
            return set;
        }
    }
    // An error where there are no threads (the browser build): then none is started.
    std::thread::available_parallelism().map_or(1, |n| n.get().min(MOST_THREADS))
}

impl Rest<'_, '_> {
    /// [`Self::reach_slice_from`] with no section cut ahead; the tests read one plane by it.
    #[cfg(test)]
    pub(in crate::verify) fn reach_slice(&self, facets: &[Triangle], z: f64, at: usize) -> Option<Rc<IndexedSlice>> {
        self.reach_slice_from(facets, z, at, None)
    }

    /// The section whose vertices law (c) samples at plane `z`.
    /// A shared slab preserves geometric membership, but not the vertices
    /// or their mean that `boundary_samples` nudges toward. No replacement
    /// sample set proves coverage of those points, so section each such
    /// plane exactly: `ahead` is that section, if a thread cut it already.
    /// Other planes reuse their exact cached section.
    fn reach_slice_from(&self, facets: &[Triangle], z: f64, at: usize, ahead: Ahead) -> Option<Rc<IndexedSlice>> {
        let s = self.island_slice(facets, z, at)?;
        if !self.slab_cache.borrow().values().any(|v| Rc::ptr_eq(v, &s)) {
            return Some(s);
        }
        self.sliced.set(self.sliced.get().saturating_add(1));
        let exact = ahead
            .unwrap_or_else(|| material_above_of(facets, self.bodies, z).ok())
            .map(|r| Rc::new(IndexedSlice::unindexed(r)));
        if exact.is_none() {
            self.note_failed(at, z);
        }
        exact
    }

    /// The exact sections of the planes of `batch` that [`Self::reach_slice`] will cut, on `n` threads. A plane that no
    /// thread cut (no thread started, or it died) is left to the caller.
    fn cut_ahead(&self, facets: &[Triangle], batch: &[(u64, usize)], n: usize) -> Vec<Ahead> {
        let mut out: Vec<Ahead> = batch.iter().map(|_| None).collect();
        if n < 2 {
            return out;
        }
        let want: Vec<(usize, f64)> = batch
            .iter()
            .enumerate()
            .filter_map(|(i, &(key, _))| {
                let z = f64::from_bits(key);
                (z.is_finite() && !self.flat.contains(&key) && self.slab_of(facets, z).is_some()).then_some((i, z))
            })
            .collect();
        if want.len() < 2 {
            return out;
        }
        let bodies = self.bodies;
        std::thread::scope(|scope| {
            let cutters: Vec<_> = want
                .chunks(want.len().div_ceil(n))
                .filter_map(|part| {
                    let cut = move || part.iter().map(|&(i, z)| (i, material_above_of(facets, bodies, z).ok())).collect::<Vec<_>>();
                    std::thread::Builder::new().spawn_scoped(scope, cut).ok()
                })
                .collect();
            for (i, section) in cutters.into_iter().filter_map(|c| c.join().ok()).flatten() {
                #[cfg(test)]
                CUT_AHEAD.with(|c| c.set(c.get() + 1));
                if let Some(slot) = out.get_mut(i) {
                    *slot = Some(section);
                }
            }
        });
        out
    }
}

/// Region and stock first, then each distinct cut plane on its own.
/// An empty plane still counts, as the old loop did.
pub(in crate::verify) fn for_each_grid(cx: &VerifyContext, rest: &Rest, each: &mut dyn FnMut(&[Point2])) -> (usize, usize, usize) {
    let mut max_raw = 0usize;
    let mut raw_sum = 0usize;
    let mut base = boundary_samples(cx.region);
    if let Some(s) = cx.stock {
        base.extend(boundary_samples(s));
    }
    emit(&base, &mut max_raw, &mut raw_sum, each);
    let Some(facets) = cx.model else {
        return (0, max_raw, raw_sum);
    };
    let mut zs: Vec<(u64, usize)> = rest.cut().iter().map(|c| (c.2.to_bits(), c.3)).collect();
    zs.sort_unstable();
    zs.dedup_by_key(|p| p.0);
    let mut slices = 0usize;
    let n = threads();
    'planes: for batch in zs.chunks(n * PER_THREAD) {
        if crate::stop::requested() || rest.law_failed() {
            break;
        }
        for (&(k, at), ahead) in batch.iter().zip(rest.cut_ahead(facets, batch, n)) {
            // #7121: a stopped job ends here, one batch at most after its stop.
            if crate::stop::requested() || rest.law_failed() {
                break 'planes;
            }
            slices += 1;
            let z = f64::from_bits(k);
            if !z.is_finite() {
                continue;
            }
            let Some(s) = rest.reach_slice_from(facets, z, at, ahead) else {
                break 'planes;
            };
            let raw = boundary_samples(s.region());
            emit(&raw, &mut max_raw, &mut raw_sum, each);
        }
    }
    (slices, max_raw, raw_sum)
}

fn emit(raw: &[Point2], max_raw: &mut usize, raw_sum: &mut usize, each: &mut dyn FnMut(&[Point2])) {
    if raw.is_empty() {
        return;
    }
    *max_raw = (*max_raw).max(raw.len());
    *raw_sum = raw_sum.saturating_add(raw.len());
    // The same first-seen bit dedup as one `SampleGrid`: a repeat cannot move a max.
    let mut seen = std::collections::HashSet::with_capacity(raw.len());
    let samples: Vec<Point2> = raw.iter().copied().filter(|q| seen.insert((q.x.to_bits(), q.y.to_bits()))).collect();
    each(&samples);
}

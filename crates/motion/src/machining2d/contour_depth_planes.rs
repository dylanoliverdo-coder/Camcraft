//! The depth ladder's indexed section readings and shared plane work budget (#6534).
//! Provenance: horizontal-plane sections from published marching-slices material and
//! overhead clearance from textbook spatial indexing; no vendor source.

use std::collections::{HashMap, hash_map::Entry};
use std::ops::Range;

use crate::geo2d::Point2;
use crate::geometry::Triangle;
use crate::geometry::slice::material_above_of;

use super::{section_index::IndexedSection, shadow::ShadowIndex};

/// Work one contour generate may spend reading planes, in facet units. A tip
/// or clearance read costs one unit per facet. A hull-clear flank read costs
/// one eighth as much, with a minimum charge of one for either.
pub(super) const MAX_PLANE_WORK: usize = 8_000_000;
pub(super) const READ_ONLY_DIVISOR: usize = 8;
#[cfg(test)]
thread_local! {
    /// The work the last owning [`Scope`] of this thread had spent when it dropped.
    pub(super) static LAST_SCOPE_WORK: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    /// Fault injection: a shadow reading at this plane fails (the section still reads).
    pub(super) static SHADOW_FAULT: std::cell::Cell<Option<f64>> = const { std::cell::Cell::new(None) };
}

/// Test hook: spend the whole shared budget of the scope this thread holds.
#[cfg(test)]
pub(super) fn exhaust_scope_for_test() {
    SHARED_WORK.with(|c| c.set(Some(MAX_PLANE_WORK)));
}

/// Flank planes sampled for a ring whose entire polyline clears the part's XY hull.
pub(super) const PROVEN_FLANK_READS: usize = 16;

thread_local! {
    /// Work spent so far by the generate that holds a [`Scope`] on this thread (`None`: no scope).
    static SHARED_WORK: std::cell::Cell<Option<usize>> = const { std::cell::Cell::new(None) };
}

/// One generate's shared plane budget (#6534): the outermost scope of a thread owns it, a nested
/// one joins it. Dropped, the owner clears it, so the next generate starts from zero.
pub(in crate::machining2d) struct Scope(bool);

impl Scope {
    pub(in crate::machining2d) fn enter() -> Scope {
        Scope(SHARED_WORK.with(|c| {
            let fresh = c.get().is_none();
            if fresh {
                c.set(Some(0));
            }
            fresh
        }))
    }
}

impl Drop for Scope {
    fn drop(&mut self) {
        if self.0 {
            #[cfg(test)]
            LAST_SCOPE_WORK.with(|l| l.set(SHARED_WORK.with(|c| c.get()).unwrap_or(0)));
            SHARED_WORK.with(|c| c.set(None));
        }
    }
}

#[cfg(test)]
thread_local! {
    /// Fresh plane readings of this thread, for the work-bound pins.
    pub(super) static FRESH_READS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

struct Plane {
    section: IndexedSection,
    full: bool,
}

/// The section (or refusal) is cached by plane. The shared shadow index
/// validates each read and tests clearance when the hull proof is unavailable.
pub(super) struct Sections<'a> {
    facets: &'a [Triangle],
    bodies: &'a [Range<usize>],
    shadow: ShadowIndex,
    cache: HashMap<u64, Result<Plane, String>>,
    work: usize,
    budget: usize,
}

impl<'a> Sections<'a> {
    pub(super) fn new(facets: &'a [Triangle], bodies: &'a [Range<usize>]) -> Self {
        Self::with_budget(facets, bodies, MAX_PLANE_WORK)
    }

    pub(super) fn with_budget(facets: &'a [Triangle], bodies: &'a [Range<usize>], budget: usize) -> Self {
        Sections { facets, bodies, shadow: ShadowIndex::new(facets), cache: HashMap::new(), work: 0, budget }
    }

    pub(super) fn read(&mut self, z: f64, full: bool) -> Result<&IndexedSection, &str> {
        let count = self.facets.len();
        let full_cost = count.max(1);
        let flank_cost = (count / READ_ONLY_DIVISOR).max(1);
        let mut spend = |cost: usize| {
            let spent = SHARED_WORK.with(|c| {
                let spent = c.get().unwrap_or(self.work).saturating_add(cost);
                if c.get().is_some() {
                    c.set(Some(spent));
                } else {
                    self.work = spent;
                }
                spent
            });
            if spent > self.budget {
                return Err(format!(
                    "the depth walk read more planes of this {count}-facet part than its work budget allows - \
                     pick the outline edges, or simplify the model"
                ));
            }
            Ok(())
        };

        let read = match self.cache.entry(z.to_bits()) {
            Entry::Vacant(entry) => entry.insert((|| {
                #[cfg(test)]
                FRESH_READS.with(|c| c.set(c.get() + 1));
                spend(if full { full_cost } else { flank_cost })?;

                // Give section errors precedence, even when a shadow also blocks the ring.
                let section = material_above_of(self.facets, self.bodies, z).map_err(|e| e.to_string())?;
                #[cfg(test)]
                if SHADOW_FAULT.with(std::cell::Cell::get) == Some(z) {
                    return Err("injected shadow failure".into());
                }
                self.shadow.validate_plane(z)?;
                Ok(Plane { section: IndexedSection::new(section), full })
            })()),
            Entry::Occupied(entry) => {
                let cached = entry.into_mut();
                if let Ok(plane) = cached
                    && full && !plane.full
                {
                    // Upgrade the allowance for this cached read without slicing twice.
                    match spend(full_cost - flank_cost) {
                        Ok(()) => plane.full = true,
                        Err(why) => *cached = Err(why),
                    }
                }
                cached
            }
        };
        read.as_ref().map(|p| &p.section).map_err(String::as_str)
    }

    /// The ring must clear both the section and any overhanging material.
    pub(super) fn clear(&mut self, pts: &[Point2], z: f64, need: f64) -> Result<bool, String> {
        let section = self.read(z, true).map_err(str::to_string)?;
        if !need.is_finite() || pts.iter().any(|p| !(p.x.is_finite() && p.y.is_finite())) {
            return Err("shadow clearance has non-finite ring samples or clearance".into());
        }
        let section_clear = section.clear(pts, need);
        Ok(section_clear && self.shadow.clear(pts, z, need))
    }
}

/// The flank planes of one level: vertex heights strictly above the tip plane and under
/// `above`. A ring not proven clear reads the lowest `max` of them; a proven ring reads an
/// even sample of [`PROVEN_FLANK_READS`] across the whole window (ends included).
pub(super) fn flank_planes(heights: &[f64], lo: f64, above: f64, proven: bool, max: usize) -> Vec<f64> {
    let window = heights.iter().copied().filter(|&v| v > lo && v < above);
    if !proven {
        return window.take(max).collect();
    }
    let all: Vec<f64> = window.collect();
    let (n, k) = (all.len(), PROVEN_FLANK_READS);
    if n <= k {
        return all;
    }
    (0..k).map(|i| all[i * (n - 1) / (k - 1)]).collect()
}

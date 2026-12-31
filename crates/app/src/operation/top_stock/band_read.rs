//! #7205 and #6555: the picked-ring band read, checked against the
//! actual tool sweep in both plans. Provenance: our own design notes.

use super::swept_read::chord_sweeps;
use super::{LaidTop, LevelStock, PriorCell, Region, Toolpath};
use crate::machining2d::capsule_region;

impl LevelStock<'_> {
    #[allow(clippy::too_many_arguments)] // The arguments of `reread`, the band and its side.
    pub(in crate::operation) fn reread_rings<E>(
        &self,
        prior: &mut PriorCell,
        notes: &mut Vec<String>,
        raw: Option<f64>,
        first: &Toolpath,
        band: Option<&Region>,
        inside: bool,
        mut plan: impl FnMut(LaidTop, &mut PriorCell) -> Result<Toolpath, E>,
    ) -> Result<Option<Toolpath>, E> {
        if let (Some(band), Some(top), Some(raw)) = (band, self.top, raw)
            && raw > top + super::super::Z_TOL
            && self.doubt.is_none()
            && prior.has_ahead()
            && let Some(z) = self.remaining(band, prior).filter(|z| *z <= top)
            // Both plans must also prove the sweep outside the band.
            && self.band_covers_sweep(first, band, prior, top)
            && let Ok(again) = plan(LaidTop::of(Some(z)), prior)
            && self.band_covers_sweep(&again, band, prior, top)
        {
            return Ok(Some(again));
        }
        // Side Auto can resolve to Inside: no sweep covers a ring in a bore.
        self.reread_as(self.along && !inside, prior, notes, raw, first, plan, |p| p)
    }

    fn band_covers_sweep(&self, path: &Toolpath, band: &Region, prior: &mut PriorCell, top: f64) -> bool {
        !path.moves.is_empty() && path.moves.iter().all(|mv| {
            // A vertical-plane arc or an arc with no radius has no sweep to prove.
            let Some(sweeps) = chord_sweeps(mv, self.tool_r, std::f64::consts::TAU) else {
                return false;
            };
            sweeps.into_iter().all(|c| {
                let Ok(sweep) = capsule_region(c.a, c.b, c.r) else {
                    return false;
                };
                match sweep.difference(band) {
                    Ok(outside) if outside.is_empty() => true,
                    Ok(_) => prior.lowered_top(f64::MAX, &sweep).is_some_and(|z| z <= top),
                    Err(_) => false,
                }
            })
        })
    }
}

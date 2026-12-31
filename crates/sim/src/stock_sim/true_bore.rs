//! A recognised through bore is air on its true circle (#7091): the
//! program verdict's credit for the columns a model's mesh fills only
//! because its facets are chords of a round hole wall.
//!
//! Provenance: elementary geometry - a facet of a curved wall is a chord
//! of the true surface and its vertices lie on that surface, so the mesh
//! of a round hole stands inside the true hole by the chord's sagitta.
//! The verdict is this codebase's own column deviation (`deviate`).
//! Nothing from vendor binaries or output.
//!
//! The law: the mesh cannot tell a round hole tessellated to a chord from
//! a hole that really has flats (a polygon, a D-flat). So the credit never
//! forgives more than a chord: a column of a through bore's chord band -
//! its centre strictly inside the trusted circle, and no deeper than
//! [`BORE_SAGITTA_LIMIT`] - has no part in it, not on top and not below;
//! a gouge charged there by the mesh's chord is no gouge, and the column
//! is unjudged (NaN), as a column of air is. The caller names every
//! credited column as not judged. The bore is trusted only when it is
//! round to the chord:
//!
//! - every wall vertex is within [`BORE_FIT_LIMIT`] of the circle, and the
//!   trusted radius is the fitted radius less the worst of them;
//! - no vertex in the bore's Z span stands inside the circle by more than
//!   the wall band (a key, a rib, a flat's own vertex);
//! - no two neighbouring wall vertices are so far apart round the axis
//!   that the straight wall between them could stand more than
//!   [`BORE_SAGITTA_LIMIT`] inside the circle (a flat, a polygon side).
//!
//! Nothing else changes: a column outside the trusted circle or deeper
//! than the band keeps the mesh's verdict, so a tool wider than the hole,
//! or off its axis, still convicts; a bore that does not run through the
//! part credits nothing (its floor is part); a column whose part top
//! stands above the bore's entry (a feature over the hole) keeps its
//! verdict.

use super::deviate::Deviation;
use super::dexel::Dexel;
use super::edge_break::rescan_worst;
use super::kernel::part_surface;

use crate::geometry::Triangle;

/// How far a wall vertex may stand off the fitted circle before the bore
/// is not trusted as round at all (the hole recogniser's own fit limit).
pub const BORE_FIT_LIMIT: f64 = 0.02;

/// The deepest a wall's chord may stand inside its true circle: the chord
/// error an import is held to (the trial model's 0.020 mm). A wider gap
/// between wall vertices refuses the bore, and the credit reaches no
/// deeper into the circle than this.
pub const BORE_SAGITTA_LIMIT: f64 = 0.02;

/// The band round the fitted circle in which a mesh vertex is read as a
/// vertex of the bore's wall.
const WALL_BAND: f64 = 0.05;

/// A vertical through bore of the model, in the verdict's own frame: the
/// axis at `(x, y)`, the radius fitted to its wall, and the Z span of its
/// wall (`z_lo` the part's bottom, `z_hi` its entry).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ThroughBore {
    pub x: f64,
    pub y: f64,
    pub r: f64,
    pub z_lo: f64,
    pub z_hi: f64,
}

impl ThroughBore {
    /// The radius the credit may trust: `r` less the worst distance of a
    /// wall vertex from the circle. `None` unless the wall is round to the
    /// chord (the module's three conditions) and has a vertex at all.
    fn trusted_radius(&self, facets: &[Triangle]) -> Option<f64> {
        let sane = [self.x, self.y, self.r, self.z_lo, self.z_hi].iter().all(|v| v.is_finite())
            && self.r > WALL_BAND
            && self.z_hi > self.z_lo;
        if !sane {
            return None;
        }
        let (mut angles, mut worst) = (Vec::new(), 0.0_f64);
        for p in facets.iter().flat_map(|t| [t.a, t.b, t.c]) {
            if p.z < self.z_lo - WALL_BAND || p.z > self.z_hi + WALL_BAND {
                continue;
            }
            let d = (p.x - self.x).hypot(p.y - self.y);
            if d < self.r - WALL_BAND {
                return None; // something stands inside the bore
            }
            let off = (d - self.r).abs();
            if off <= WALL_BAND {
                worst = worst.max(off);
                angles.push((p.y - self.y).atan2(p.x - self.x));
            }
        }
        if angles.is_empty() || worst > BORE_FIT_LIMIT {
            return None;
        }
        angles.sort_by(f64::total_cmp);
        let wrap = angles.first().zip(angles.last()).map_or(std::f64::consts::TAU, |(a, b)| a + std::f64::consts::TAU - b);
        let gap = angles.windows(2).map(|w| w[1] - w[0]).fold(wrap, f64::max);
        let sagitta = self.r * (1.0 - (gap * 0.5).min(std::f64::consts::FRAC_PI_2).cos());
        (sagitta <= BORE_SAGITTA_LIMIT).then_some(self.r - worst)
    }
}

/// Clear `dev`'s gouge columns that stand in the chord band of one of
/// `bores`; returns, for each bore that cleared any, the bore and how
/// many columns it cleared. `dex` is the verdict's own lattice and
/// `facets` the part it judged; a lattice that does not match `dev`
/// credits nothing.
pub fn credit_through_bores(
    dev: &mut Deviation,
    dex: &Dexel,
    facets: &[Triangle],
    bores: &[ThroughBore],
) -> Vec<(ThroughBore, usize)> {
    if dev.gouge_cells == 0 || bores.is_empty() {
        return Vec::new();
    }
    if dev.cells_x != dex.nx || dev.cells_y != dex.ny || dev.cell != dex.cell || dev.dev.len() != dex.nx * dex.ny {
        return Vec::new();
    }
    let trusted: Vec<(ThroughBore, f64)> =
        bores.iter().filter_map(|b| b.trusted_radius(facets).map(|r| (*b, r))).collect();
    if trusted.is_empty() {
        return Vec::new();
    }
    let tol = dev.tol;
    let part = part_surface(facets, dex.x0, dex.y0, dex.cell, dex.nx, dex.ny);
    let mut counts = vec![0usize; trusted.len()];
    for iy in 0..dex.ny {
        for ix in 0..dex.nx {
            let k = ix + iy * dex.nx;
            let v = dev.dev[k];
            if v.is_nan() || v >= -tol {
                continue;
            }
            let c = dex.center(ix, iy);
            let p = part[k];
            let hit = trusted.iter().position(|(b, r)| {
                let d = (c.x - b.x).hypot(c.y - b.y);
                d < *r && d > *r - BORE_SAGITTA_LIMIT && p <= b.z_hi + tol
            });
            if let Some(i) = hit {
                dev.dev[k] = f64::NAN;
                counts[i] += 1;
            }
        }
    }
    let credited: Vec<(ThroughBore, usize)> =
        trusted.iter().zip(counts).filter(|(_, n)| *n > 0).map(|((b, _), n)| (*b, n)).collect();
    if !credited.is_empty() {
        recount(dev, dex);
        for (b, n) in &credited {
            tracing::debug!(x = b.x, y = b.y, r = b.r, cells = n, "#7091: chord band of a through bore not judged");
        }
    }
    credited
}

/// The gouge aggregates read again from the columns. A two-sided verdict
/// (`carry_verdict::merge`) counts a column once per side, so taking one
/// off per cleared column could leave a count with no column behind it;
/// every column still convicted is counted once, at its own value.
fn recount(dev: &mut Deviation, dex: &Dexel) {
    let a2 = dex.cell * dex.cell;
    let tol = dev.tol;
    let (cells, volume) = dev.dev.iter().filter(|v| **v < -tol).fold((0usize, 0.0_f64), |(n, s), v| (n + 1, s - v * a2));
    dev.gouge_cells = cells;
    dev.gouge_volume = volume.max(0.0);
    rescan_worst(dev, dex);
}

#[cfg(test)]
#[path = "true_bore_tests.rs"]
mod tests;

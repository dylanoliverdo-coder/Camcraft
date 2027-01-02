//! #9337's R-plane crossing proofs on the round stock (#9850 review):
//! the upright cylinder the stock's exact geometry names, the roof proof
//! over the whole mesh, and the three exact proofs that clear a rapid's
//! crossing where the mesh-wall test refused.
//!
//! Provenance: a cylinder's axis and radius from its placement, and a
//! disc's distance to a circle, are textbook analytic geometry; the
//! prior-grid peak is the re-machining prior's own over-estimate
//! (`super::drill_prior`). Our own design notes; no vendor material
//! consulted.

use crate::geo2d::Point2;
use crate::geometry::{quat_rotate_point, Point3, Triangle};
use crate::schema::Location;
use crate::stock_sim::{Columns, Dexel};

use super::TOL;
use super::super::drill_prior::PriorRead;

/// The setup's round stock as an exact upright cylinder (#9850 review):
/// its axis centre in XY and its true radius. Only an UPRIGHT cylinder is
/// one - a bar lying on its side (axis not parallel to the setup Z) has
/// no XY disc to clear, and the credit and the proofs below are the
/// upright round's; a lying stock keeps the grid's read, as a box does.
#[derive(Clone, Copy, Debug)]
pub(in crate::operation) struct RoundCyl {
    center: Point2,
    radius: f64,
}

impl RoundCyl {
    /// The exact cylinder of a `Cylinder` stock shape at `loc`, or `None`
    /// when it is not upright: the local Z axis rotated by the placement
    /// must stand parallel to the setup Z. A non-finite axis or radius is
    /// `None` - the safe side is the grid's read, never a proof.
    pub(in crate::operation) fn of(diameter: f64, loc: &Location) -> Option<RoundCyl> {
        let axis = quat_rotate_point(loc.rot, Point3::new(0.0, 0.0, 1.0));
        // #9850 review 6567953595 NIT: the tilt test reads the axis's own
        // x/y spread - linear in the tilt. `1 - |z|` is quadratic (a
        // 0.081 deg tilt reads parallel at TOL = 1e-6).
        if !axis.z.is_finite() || axis.x.hypot(axis.y) > TOL {
            return None;
        }
        let radius = 0.5 * diameter;
        if !radius.is_finite() || radius <= 0.0 {
            return None;
        }
        // #9850 review: a non-finite centre is unknown, never a proof.
        if !loc.pos.x.is_finite() || !loc.pos.y.is_finite() {
            return None;
        }
        Some(RoundCyl { center: Point2::new(loc.pos.x, loc.pos.y), radius })
    }

    /// The distance from `q` to the cylinder's wall circle, negative
    /// inside: the exact analytic reading the mesh-wall test replaced
    /// (#9850 review: a lying bar's facets are not walls of an upright
    /// disc, and the mesh's chords read inside the true circle).
    fn wall_dist(&self, q: Point2) -> f64 {
        (q.x - self.center.x).hypot(q.y - self.center.y) - self.radius
    }

    /// The centre carried into the generation frame the way the stock's
    /// facets are (#9850 review): `WcsYaw::enter` turns the round with
    /// them, so the exact proofs judge the cylinder where the rapid
    /// travels.
    pub(in crate::operation) fn rotate_xy(&mut self, rot: &super::super::wcs_yaw::Rot2) {
        self.center = rot.p2(self.center);
    }

    /// The same round with its centre less the offset `o` (#9850 review
    /// 6564841833): the per-place test of `r_plane_open` asks each place
    /// of a pattern folder against its own disc. The cycle's rapid
    /// travels at the operation's own position, and place i stands `o`
    /// from it, so place i's disc is outside this round exactly when the
    /// round's centre less that offset puts the rapid's place outside.
    pub(in crate::operation) fn centre_less(&self, o: [f64; 3]) -> RoundCyl {
        RoundCyl {
            center: Point2::new(self.center.x - o[0], self.center.y - o[1]),
            radius: self.radius,
        }
    }
}

/// Nothing of `part` or `stock` stands over `r_z`. An empty mesh is no
/// material (a stock-source drill passes the part as empty, #7436). A
/// non-finite height is unknown and blocks the proof: the safe side is
/// to leave the refusal standing. The peak is the highest finite vertex,
/// so a disc that meets no facet (the rim) is still cleared when R is
/// at or over the whole stock.
pub(super) fn nothing_stands_over(part: &[Triangle], stock: &[Triangle], r_z: f64) -> bool {
    if !r_z.is_finite() {
        return false;
    }
    let mut peak = f64::NEG_INFINITY;
    for t in part.iter().chain(stock) {
        for p in [t.a, t.b, t.c] {
            if !p.z.is_finite() {
                return false;
            }
            peak = peak.max(p.z);
        }
    }
    peak.is_finite() && r_z >= peak - TOL
}

/// Proof (a) of the #9850 review: every finite cell of the prior grid
/// stands at or below `r_z`, so nothing stands over R anywhere - the rim
/// included, where the disc meets no facet. The grid over-estimates the
/// stock (drill_prior's own law), so a peak at or under R proves it. A
/// NaN or +inf cell is unknown and blocks the proof (#9850 review: it is
/// not silently skipped); the #9103 air sentinel is the minus infinity,
/// which stands under every R. A grid with no finite cell is all air,
/// which stands over nothing.
pub(super) fn grid_peak_under(dex: &Dexel, r_z: f64) -> bool {
    if !r_z.is_finite() {
        return false;
    }
    let cols = Columns::of_grid(dex);
    let mut peak = f64::NEG_INFINITY;
    let mut unknown = 0usize;
    for iy in 0..cols.ny() {
        for ix in 0..cols.nx() {
            let z = cols.top_at(ix, iy);
            if z.is_nan() || (z.is_infinite() && z.is_sign_positive()) {
                // unknown cell: the safe side blocks
                unknown += 1;
                continue;
            }
            if z.is_finite() {
                peak = peak.max(z);
            }
        }
    }
    unknown == 0 && r_z >= peak - TOL
}

/// Proof (b) of the #9850 review: the tool disc (`q`, `body`) does not
/// meet the exact analytic cylinder - its whole body stands at or beyond
/// the wall - so no stock stands under the disc, and the rapid down to R
/// travels in air outside the round.
pub(super) fn disc_outside_round(cyl: RoundCyl, q: Point2, body: f64) -> bool {
    q.x.is_finite() && q.y.is_finite() && body.is_finite() && cyl.wall_dist(q) >= body - TOL
}

/// The grid's read `pb` stands at or under `r_z` (#9850 review, NIT: the
/// `cut_by` convention - the #9103 air sentinel `NEG_INFINITY` is "no
/// material here", which stands under every R; a NaN or +inf reads
/// unknown and blocks). The per-place test of `r_plane_open` reads each
/// place's material with it (#9850 review 6564841833).
pub(super) fn read_at_or_under(pb: Option<f64>, r_z: f64) -> bool {
    match pb {
        Some(z) => (z.is_finite() && r_z >= z - TOL) || (z.is_infinite() && z.is_sign_negative()),
        None => false,
    }
}

/// The grid of the whole-stock proof (#9850 review 6583979693): the grid
/// that holds no cut which does not post. In a pattern folder that is the
/// world grid ([`PriorRead::per_place`]). The grid in the first place's
/// frame stands for it only while Copy 1 is on; with Copy 1 off it holds
/// the cut of that copy, which is not in the program, so there is no grid
/// and the crossing stays. Outside a folder it is the prior grid.
pub(super) fn whole_stock_grid(prior: Option<PriorRead<'_>>, folded: bool, first_off: bool) -> Option<&Dexel> {
    let p = prior?;
    match p.per_place {
        Some(world) if folded => Some(world),
        _ if folded && first_off => None,
        _ => Some(p.dex),
    }
}

/// The prior grid clears the crossing for the disc (`q`, `body`) at the
/// R plane `r_z`, under the review's proofs, cheapest first:
/// (b) the disc stands wholly outside the exact cylinder, or the
/// disc-local read `pb` stands at or under `r_z` - both Place-1-local:
/// they read the disc at the operation's own place alone, and in a
/// pattern folder every copy posts its own rapid, so a copy at another
/// place is proved by nothing from Place 1's disc (#9850 review, and
/// #9850 review 6567953595 BLOCKER 2: an air corner or a disabled
/// Copy 1's read at Place 1 must not disarm the folder's gate). `outside`
/// (the caller's `!drills.folded()`) gates both. (a) Else every finite
/// cell of the grid stands at or under `r_z` - the whole-stock proof
/// that clears every place at once. `None` is the safe side: no proof,
/// the refusal stands.
pub(super) fn disc_clears_round(
    cyl: RoundCyl,
    grid: Option<&Dexel>,
    q: Point2,
    body: f64,
    r_z: f64,
    pb: Option<f64>,
    outside: bool,
) -> bool {
    if outside && disc_outside_round(cyl, q, body) {
        return true;
    }
    if outside && read_at_or_under(pb, r_z) {
        return true;
    }
    if grid.is_some_and(|dex| grid_peak_under(dex, r_z)) {
        return true;
    }
    false
}

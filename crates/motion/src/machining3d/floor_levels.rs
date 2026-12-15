//! Provenance: our own flat-floor discovery over the public triangle mesh and depth ladder (#2088).
//! #5446 keeps each of those levels on the face that asked for it.

use super::params::Pocket3DParams;
use crate::geo2d::{GeoError, Loop, Point2, Region};
use crate::geometry::Triangle;
use crate::machining2d::{GenError, MAX_PASSES, cut_levels_under, ladder_stepdown};

/// Same closeness the islands law uses: a flat and a ladder plane within
/// this are one level, and a flat no further than one axial allowance
/// above a plane takes that plane's place on the face.
fn close(a: f64, b: f64) -> bool {
    (a - b).abs() <= super::rest::EPS
}

/// The largest Z spread (mm) of a triangle that still counts as a flat
/// floor: a level face that a setup rotation (`turn_part`) moved by f64
/// rounding only (#5795). A real slope is far steeper.
const FLAT_SPREAD: f64 = 1e-6;

/// How far (mm) over Bottom Z a flat floor still gets its own level when
/// `stock_to_leave == 0`: Bottom Z typed to three decimals just under a
/// floor must clear that floor, not stop one stepdown over it (#5795).
const NEAR_BOTTOM: f64 = 1e-3;

/// Keep the regular ladder and include flat floors above its first lower
/// plane, and a flat floor within [`NEAR_BOTTOM`] over Bottom Z (or
/// across `[bottom_z, top_z)` when `stock_to_leave > 0`, so deeper floors
/// also receive their allowance level). The existing per-level material
/// checks still decide where to cut.
pub(super) fn cut_levels(
    facets: &[Triangle],
    p: &Pocket3DParams,
    stepdown: f64,
) -> Result<Vec<f64>, GenError> {
    let mut zs = cut_levels_under(p.top_z, p.links.approach.stock_top, p.bottom_z, stepdown)?;
    // An existing Top Z stock pass can already add one to the regular budget.
    let limit = zs.len().max(MAX_PASSES as usize);
    let Some(first) = zs.iter().copied().find(|z| *z < p.top_z) else {
        return Ok(zs);
    };
    for t in facets {
        // Horizontal faces only (rounding spread allowed, #5795). A sloped
        // triangle is not a flat floor. `flat_cut_z` is that predicate, so
        // the Z list and the bands cannot disagree.
        if let Some(z) = flat_cut_z(t, p, first) {
            zs.push(z);
        }
    }
    zs.sort_by(|a, b| b.total_cmp(a));
    zs.dedup_by(|a, b| (*a - *b).abs() <= 1e-9);
    if zs.len() > limit {
        return Err(GenError::Invalid(format!(
            "shallow floor levels need more than {limit} passes - simplify the model"
        )));
    }
    Ok(zs)
}

/// The stepdown of the coarse ladder: the approach's ladder mode
/// (#2012) applied to the operation's stepdown over its own span.
pub(super) fn coarse_step(p: &Pocket3DParams) -> f64 {
    ladder_stepdown(&p.links.approach, p.top_z, p.bottom_z, p.stepdown)
}

/// One flat floor's cut. `z` is the level [`cut_levels`] adds
/// (`face + stock_to_leave`). `cover` is that face grown by the tool's
/// radial reach (`radius + stock_to_leave`), which [`super::tool_fit`]
/// insets back off, so the cutter centre fills the face and the tool
/// covers the band around it.
pub(super) struct FlatBand {
    pub z: f64,
    pub cover: Region,
}

/// The regular ladder planes of the step that [`cut_levels`] was given.
/// The caller hands that step on with the list, so a flat level whose
/// height matches a plane of some other ladder (a half step, a finer
/// mode) is still a flat level (#5446 review). `None`: the list has no
/// flat levels (the rotary air split), and every level is left alone.
fn regular_planes(p: &Pocket3DParams, step: Option<f64>) -> Result<Vec<f64>, GenError> {
    match step {
        Some(s) if s.is_finite() && s > 0.0 => Ok(cut_levels_under(p.top_z, p.links.approach.stock_top, p.bottom_z, s)?),
        Some(s) => Err(GenError::Invalid(format!("flat floor levels: the ladder step {s} is not a positive length"))),
        None => Ok(Vec::new()),
    }
}

/// Flats [`cut_levels`] would add, each as one band. The first-plane
/// test uses the coarse step: with a positive allowance the test does
/// not read it, and with none the coarse plane is the deeper of the two
/// ladders, so every flat either ladder posts is here. A band no level
/// list contains is unused.
pub(super) fn flat_bands(
    facets: &[Triangle],
    p: &Pocket3DParams,
    radius: f64,
) -> Result<Vec<FlatBand>, GenError> {
    let ladder = cut_levels_under(
        p.top_z,
        p.links.approach.stock_top,
        p.bottom_z,
        coarse_step(p),
    )?;
    let Some(first) = ladder.into_iter().find(|z| *z < p.top_z) else {
        return Ok(Vec::new());
    };
    let reach = radius + p.stock_to_leave;
    if !reach.is_finite() || reach < 0.0 {
        return Err(GenError::Invalid("flat floor band is not finite".into()));
    }
    let mut groups: Vec<(f64, Vec<Loop>)> = Vec::new();
    for t in facets {
        let Some(z) = flat_cut_z(t, p, first) else {
            continue;
        };
        let Some(face) = face_loop(t)? else { continue };
        let slot = groups.iter().position(|(gz, _)| (gz - z).abs() <= 1e-9);
        match slot {
            Some(i) => {
                // `cut_levels` keeps the higher of a 1e-9 cluster.
                if z > groups[i].0 {
                    groups[i].0 = z;
                }
                groups[i].1.push(face);
            }
            None => groups.push((z, vec![face])),
        }
    }
    let mut bands = Vec::with_capacity(groups.len());
    for (z, faces) in groups {
        let cover = Region::union_all(faces)
            .map_err(GenError::Geo)?
            .offset(reach)
            .map_err(GenError::Geo)?;
        if !cover.is_empty() {
            bands.push(FlatBand { z, cover });
        }
    }
    Ok(bands)
}

/// The flat-floor plan of one ladder, computed once. `step` is the step
/// [`cut_levels`] built `zs` with. A ladder without one (the rotary air
/// split, which does not discover flats) or whose planes are all regular
/// gets no bands, so it pays nothing and changes nothing.
pub(super) struct FlatPlan {
    regular: Vec<f64>,
    bands: Vec<FlatBand>,
    /// The footprint outside every stock outline the run knows: the air
    /// band a ring level is entered from and restarts in (#1950, #5445).
    /// A flat level keeps it beside its band, so its entries and access
    /// stay as the whole level had them (#5446 review). `None`: no outline.
    air: Option<Region>,
}

impl FlatPlan {
    pub(super) fn new(
        (facets, footprint): (&[Triangle], &Region),
        p: &Pocket3DParams,
        (zs, step): (&[f64], Option<f64>),
        radius: f64,
        outlines: [Option<&Region>; 2],
    ) -> Result<Self, GenError> {
        let regular = regular_planes(p, step)?;
        let off_ladder = zs.iter().any(|z| regular.iter().all(|q| (q - z).abs() > super::rest::EPS));
        let bands = if !regular.is_empty() && off_ladder {
            flat_bands(facets, p, radius)?
        } else {
            Vec::new()
        };
        let mut air: Option<Region> = None;
        for o in outlines.into_iter().flatten() {
            air = Some(air.as_ref().unwrap_or(footprint).difference(o)?);
        }
        Ok(Self { regular, bands, air })
    }

    /// [`limit_flats`] for one level: after the rest mask, before the
    /// empty skip.
    pub(super) fn limit(&self, target: Region, z: f64, leave: f64) -> Result<FlatLimit, GenError> {
        limit_flats(target, z, leave, &self.bands, &self.regular, self.air.as_ref())
    }
}

/// One level after the flat-floor limit.
pub(super) struct FlatLimit {
    pub target: Region,
    /// Bands a regular plane gives to a flat above it. The ladder
    /// subtracts these from the cutter centre after [`super::tool_fit`]
    /// insets, so the inset runs once. Subtracting them from `target`
    /// first would inset twice and leave a ring two allowances wide.
    pub withhold: Option<Region>,
    /// `false` when this level does not clear its whole region: a flat
    /// band, or a plane that gave a band up. The ladder then keeps the
    /// previous whole-region cleared plane, so a deeper entry does not
    /// rapid through stock this level left standing.
    pub whole: bool,
}

impl FlatLimit {
    /// The cutter centre of this level with the withheld bands taken
    /// off. One inset only: a band is already the face grown by the
    /// reach that [`super::tool_fit`] removes.
    pub(super) fn hold_back(&self, center: Region) -> Result<Region, GenError> {
        match self.withhold.as_ref() {
            Some(hold) => Ok(center.difference(hold)?),
            None => Ok(center),
        }
    }
}

/// `target` is one level's area after the rest mask. A flat-only plane
/// keeps the intersection with its band, and with `air` (no stock there to
/// lap) so it is entered and restarted from the air beside the stock as
/// the whole level was (no band: nothing, never a full lap). Stock past
/// the part and the floor round a raised feature wait for the next
/// regular plane. A regular
/// plane within one axial allowance under a flat gives that band up and
/// keeps the rest of the region. Leave 0 does not replace a plane. A
/// flat that lands on a plane stays that full level.
pub(super) fn limit_flats(
    target: Region,
    z: f64,
    leave: f64,
    bands: &[FlatBand],
    regular: &[f64],
    air: Option<&Region>,
) -> Result<FlatLimit, GenError> {
    if bands.is_empty() || target.is_empty() {
        return Ok(FlatLimit {
            target,
            withhold: None,
            whole: true,
        });
    }
    if !regular.iter().any(|q| close(*q, z)) {
        let mut cover: Option<Region> = None;
        for b in bands {
            if close(b.z, z) {
                cover = Some(match cover {
                    None => b.cover.clone(),
                    Some(have) => have.union(&b.cover)?,
                });
            }
        }
        let Some(cover) = cover else {
            return Ok(FlatLimit {
                target: Region::empty(),
                withhold: None,
                whole: false,
            });
        };
        // Only the band: stock past the part and the floor round a raised
        // feature keep the stepdown of the next regular plane (#5446). The
        // air beside the stock holds no stock: its entries stay.
        let cover = match air {
            Some(a) => cover.union(a)?,
            None => cover,
        };
        return Ok(FlatLimit {
            target: target.intersect(&cover)?,
            withhold: None,
            whole: false,
        });
    }
    if leave <= 0.0 {
        return Ok(FlatLimit {
            target,
            withhold: None,
            whole: true,
        });
    }
    let mut withhold: Option<Region> = None;
    for b in bands {
        let gap = b.z - z;
        if gap > super::rest::EPS && gap <= leave + super::rest::EPS {
            withhold = Some(match withhold {
                None => b.cover.clone(),
                Some(have) => have.union(&b.cover)?,
            });
        }
    }
    let whole = withhold.is_none();
    Ok(FlatLimit {
        target,
        withhold,
        whole,
    })
}

/// The cut height of one up-facing flat face, or none when [`cut_levels`]
/// would not push it. Same predicate, so the Z list and the bands cannot
/// disagree. A face counts when its corner Zs differ by at most
/// [`FLAT_SPREAD`] (#5795). The level is the highest corner plus the stock
/// to leave, so it never goes under a corner of the floor.
fn flat_cut_z(t: &Triangle, p: &Pocket3DParams, first: f64) -> Option<f64> {
    let high = t.a.z.max(t.b.z).max(t.c.z);
    let low = t.a.z.min(t.b.z).min(t.c.z);
    // `f64::max`/`min` pass over a NaN corner, and `Triangle::normal`
    // returns `Point3::ZERO` when `len2 > 0.0` is false, so `normal().z`
    // is `0.0` and does not compare above 0. A NaN triangle is skipped.
    let facing_up = t.normal().z.partial_cmp(&0.0) == Some(std::cmp::Ordering::Greater);
    if high - low > FLAT_SPREAD || !facing_up {
        return None;
    }
    let z = high + p.stock_to_leave;
    let in_band = if p.stock_to_leave > 0.0 {
        z >= p.bottom_z
    } else {
        z > first || (z >= p.bottom_z && z <= p.bottom_z + NEAR_BOTTOM)
    };
    // These finite bounds also exclude NaN and overflowing sums.
    if in_band && z < p.top_z {
        Some(z)
    } else {
        None
    }
}

/// One triangle as a CCW material loop. A degenerate face is no band.
/// A non-finite vertex is still a refusal.
fn face_loop(t: &Triangle) -> Result<Option<Loop>, GenError> {
    let pts = vec![
        Point2::new(t.a.x, t.a.y),
        Point2::new(t.b.x, t.b.y),
        Point2::new(t.c.x, t.c.y),
    ];
    let forward = match Loop::new(pts.clone()) {
        Ok(loop_) => loop_,
        Err(GeoError::Invalid(_)) => return Ok(None),
        Err(e) => return Err(GenError::Geo(e)),
    };
    let area = forward.area();
    if area.abs() <= 1e-9 {
        return Ok(None);
    }
    if area > 0.0 {
        return Ok(Some(forward));
    }
    let mut rev = pts;
    rev.reverse();
    match Loop::new(rev) {
        Ok(loop_) => Ok(Some(loop_)),
        Err(GeoError::Invalid(_)) => Ok(None),
        Err(e) => Err(GenError::Geo(e)),
    }
}

//! The source law of the V-carve (#9097): a whole model gives its section at
//! Top as the outline, and the carve is INSIDE it. That is right for a model
//! of only the letters. In a part with an engraved letter the section is the
//! part less the letter, so the carve would cut the finished land round it.
//!
//! What tells the two apart is the material under Top beside the outline:
//!
//! - **A flat floor** there is the bottom of an engraving, or the shoulder
//!   of a stepped part. The walls of a letter with draft are never flat.
//! - **A hole of the outline that the model closes** under Top is an
//!   engraving with a sloped or a round floor. The hole of a letter O is
//!   open to the bottom, also when its walls slope. A letter whose sloped
//!   hole closes above the bottom has the shape of an engraving: refused.
//!
//! The faces are read as they are, with no sampled planes: a floor thinner
//! than any sample still shows.
//!
//! Not found by this law: an engraving with no flat floor that runs out
//! through a side of the part, or that has a through hole in it.
//!
//! Provenance: our own; the projection of the faces of a closed solid
//! (computational geometry textbook material). No vendor material consulted.

use crate::geo2d::{Point2, Region};
use crate::geometry::slice::{self, SliceError};
use crate::geometry::{Point3, Triangle};

use super::face::GenError;

/// A floor less than this under Top is the noise of the top face, mm: the
/// gouge laws read no less. Only for a floor at the side of the outline: a
/// dip inside it is a hole of the outline, and that is refused at each depth.
const LEAST_DEPTH: f64 = 0.01;
/// Half the width of the narrowest floor or hole that counts, mm: edges
/// that lie on one another leave slivers on the grid.
const HALF_WIDTH: f64 = 0.005;
/// The least share of a flat facet's normal along Z (0.1 degree). The first
/// facet under a rounded top edge leans by more.
const FLAT: f64 = 0.999_998_5;
/// The way out. A tilted operation takes no picked edges, so the second
/// half stands on its own.
const FIX: &str = "pick the edges of the engraving, or (also on a tilted plane) use a model of only the letters as the source";

/// Refuses by name a model that is not a carving shape: `outline` is its
/// section at `top`, and `facets` are the model, in the same frame.
///
/// # Errors
/// [`GenError::Invalid`] with what the model has under Top, and the region
/// errors of an unusable mesh.
pub fn carving_shape(facets: &[Triangle], outline: &Region, top: f64) -> Result<(), GenError> {
    if let Some(depth) = floor_beside(facets, outline, top)? {
        return Err(GenError::Invalid(format!(
            "V-Carve cuts inside the outline of the model at Top of Part Z, and this model has a flat floor {depth:.3} mm under Top beside that outline: it is an engraved or a stepped part, and the carve would cut its finished top face, not the engraving - {FIX}"
        )));
    }
    if closes_a_hole(facets, outline, top)? {
        return Err(GenError::Invalid(format!(
            "V-Carve cuts inside the outline of the model at Top of Part Z, and this model closes a hole of that outline under Top: it is an engraved part, and the carve would cut its finished top face, not the engraving - {FIX}, with each hole of a letter open to the bottom of the model"
        )));
    }
    Ok(())
}

/// How far under `top` the highest flat floor beside `outline` is.
fn floor_beside(facets: &[Triangle], outline: &Region, top: f64) -> Result<Option<f64>, GenError> {
    let floors: Vec<Triangle> = facets.iter().filter(|t| is_floor(t, top - LEAST_DEPTH)).copied().collect();
    if floors.is_empty() || !wide(&shadow_below(&floors, top)?.difference(outline)?)? {
        return Ok(None);
    }
    let mid = |t: &Triangle| Point2::new((t.a.x + t.b.x + t.c.x) / 3.0, (t.a.y + t.b.y + t.c.y) / 3.0);
    let highest = |beside: bool| {
        floors.iter().filter(|t| !beside || !outline.contains(mid(t))).map(|t| t.a.z).reduce(f64::max)
    };
    Ok(highest(true).or_else(|| highest(false)).map(|z| top - z))
}

/// Whether `t` is flat, faces up and is wholly under `z`.
fn is_floor(t: &Triangle, z: f64) -> bool {
    let n = (t.b - t.a).cross(t.c - t.a);
    let len = (n.x * n.x + n.y * n.y + n.z * n.z).sqrt();
    len > 0.0 && n.z >= FLAT * len && t.a.z.max(t.b.z).max(t.c.z) < z
}

/// Whether the model has material under the whole of one hole of `outline`.
/// What stands in a hole (the island of an engraved O) is part of the
/// outline, with its own holes: each hole is judged alone.
fn closes_a_hole(facets: &[Triangle], outline: &Region, top: f64) -> Result<bool, GenError> {
    let mut holes = Vec::new();
    for l in outline.loops().iter().filter(|l| !l.is_ccw()) {
        holes.push(Region::new(vec![l.clone()])?);
    }
    for (i, hole) in holes.iter().enumerate() {
        let mut void = hole.difference(outline)?;
        for (j, other) in holes.iter().enumerate() {
            let inside = other.loops().first().and_then(|l| l.points().first()).is_some_and(|p| hole.contains(*p));
            if j != i && inside && other.area() < hole.area() {
                void = void.difference(other)?;
            }
        }
        let Some((lo, hi)) = void.bounds() else { continue };
        if !wide(&void)? {
            continue;
        }
        let near: Vec<Triangle> = facets.iter().filter(|t| meets(t, lo, hi)).copied().collect();
        let under = shadow_below(&near, top)?;
        if !under.is_empty() && !wide(&void.difference(&under)?)? {
            return Ok(true);
        }
    }
    Ok(false)
}

/// The XY shadow of the up-facing faces under `z`, each clipped to the half
/// space under the plane: `slice::shadow_above` of the model mirrored in Z.
/// The mirror keeps the XY winding, so the order of each facet is turned
/// over: an up-facing facet is a down-facing one of the mirror.
fn shadow_below(facets: &[Triangle], z: f64) -> Result<Region, GenError> {
    let m = |p: Point3| Point3::new(p.x, p.y, -p.z);
    let mirrored: Vec<Triangle> = facets.iter().map(|t| Triangle::new(m(t.a), m(t.c), m(t.b))).collect();
    slice::shadow_above(&mirrored, -z).map_err(from_slice)
}

/// Whether the XY box of `t` meets the box `lo`..`hi`.
fn meets(t: &Triangle, lo: Point2, hi: Point2) -> bool {
    let over = |v: [f64; 3], lo: f64, hi: f64| v.iter().any(|x| *x >= lo) && v.iter().any(|x| *x <= hi);
    let [a, b, c]: [Point3; 3] = [t.a, t.b, t.c];
    over([a.x, b.x, c.x], lo.x, hi.x) && over([a.y, b.y, c.y], lo.y, hi.y)
}

/// Whether `r` is somewhere wider than the slivers of the grid.
fn wide(r: &Region) -> Result<bool, GenError> {
    Ok(!r.is_empty() && !r.offset(-HALF_WIDTH)?.is_empty())
}

fn from_slice(e: SliceError) -> GenError {
    match e {
        SliceError::Geo(g) => GenError::Geo(g),
        other => GenError::Invalid(other.to_string()),
    }
}

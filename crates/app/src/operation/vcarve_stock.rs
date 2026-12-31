//! The source law of a V-Carve of the stock (#9170). A box stock has no
//! engraving, so #9097 passes it, and the carve covers the whole stock. When
//! an engraved part stands in that stock, the carve cuts the finished land of
//! the part. So each part of the setup that the carve can reach is read with
//! the rule of #9097 too, and an engraved or a stepped one is refused by name.
//!
//! That rule reads flat floors, so it says nothing of an engraving in a top
//! that slopes or is round. A part with such a face above Bottom is refused
//! too: only a part with a flat top is carved.
//!
//! The rule of #9097 reads which side of a facet is outside, so a body over
//! Bottom that does not tell it is refused last (#9200, `vcarve_winding`). The
//! source itself, a whole model or a stock with the shape of a model, is
//! judged in the same way.
//!
//! A part that the carve cannot touch is not read: it is under Bottom, or
//! beside the stock (with picks: beside the area that they enclose). A part that lies under Top, and above Bottom, is read at
//! its own top.
//!
//! Picks on the stock (#9193), for example its top face, carve only the area
//! that they enclose. When that area covers land of the part, the same rules
//! hold. A flat floor in the area that is under Top and above Bottom is a
//! finished face that the carve goes through, so it is refused: Bottom at that
//! floor carves. When the area covers no land of the part, a steep face in a
//! recess of that part (the edges of the engraving) is a wall of the
//! engraving, and it is carved. A flatter one is a finished floor. A steep
//! face that stands over the cut of the V-bit at its place is refused (#9229):
//! a wall that is flatter than the flank, or a ridge in the recess. So is a
//! part that stands over Top beside the area, where the flank cuts it. No rule
//! for such an area reads which side is outside, so #9200 does not judge it.
//!
//! Provenance: our own glue over `machining2d::carving_shape` (its head names
//! its sources). No vendor material consulted.

use std::ops::Range;

use flecs_ecs::prelude::{Entity, World};

use super::super::material::{material_of, section};
use super::super::{GenError, GeoSel, OpParams, SrcRef, fold_height};
use super::winding;
use crate::cl::TiltedFrame;
use crate::geo2d::{Loop, Point2, Region};
use crate::geometry::Triangle;
use crate::machining2d::CarveCone;
use crate::tools::ToolKind;
use crate::{machining2d, model, setup_align, stock_source};

#[path = "vcarve_stock_stamp.rs"]
mod parts_stamp;
pub(in crate::operation) use parts_stamp::stamp;

/// A part whose top is over Bottom by no more than this is not cut, mm: the
/// float noise of an import.
const TOUCH: f64 = 1e-6;
/// How far inside its edge a picked area is read, mm: an edge that lies on an
/// edge of the part leaves slivers on the grid.
const EDGE: f64 = 0.005;
/// The section of a part is read this far under Top, mm: Top can lie in the
/// plane of a flat face. A face nearer than this to Top is at Top.
const UNDER: f64 = 1e-3;
/// The share of a facet's normal along Z, up or down, between a wall and a
/// flat face (0.1 degree from each, as `machining2d::carving_shape` reads a flat floor).
const LEANS: Range<f64> = 0.001_745..0.999_998_5;
/// The same share for the flattest wall that counts as a wall of an engraving:
/// 30 degrees from flat, the flank of a V-bit of 120 degrees. A flatter face
/// is a floor.
const WALL: f64 = 0.867;
/// What the carve does to a face that leans, and the way out.
const LEANING: &str = "V-Carve of the stock reaches a sloped or a round face of this part, and it would cut that finished face - set Bottom of Part Z above the part, pick the edges of the engraving, or (also on a tilted plane) use a model of only the letters as the source";
/// The same in a recess, where the edges are picked already.
const LEANING_FLOOR: &str = "the picked recess has a sloped or a round floor over Bottom of Part Z, and the V-Carve would cut that finished face - set Bottom of Part Z above that floor, or use a model of only the letters as the source";

/// What the picks of a V-Carve enclose, and the V-bit that carves it.
struct Picked<'a> {
    /// The picked area.
    whole: &'a Region,
    /// The same, read [`EDGE`] inside its edge.
    inner: Region,
    /// `None` when the generator refuses the tool or the heights.
    cone: Option<CarveCone>,
}

/// The parts that stand in the setup, by name: the set of
/// `setup_align::parts_facets_in`, one at a time.
fn parts(world: &World) -> Vec<(String, Entity)> {
    let skip = stock_source::stock_only_model(world);
    model::model_entities(world).into_iter().filter(|(_, e)| stock_source::judged(world, e, skip)).collect()
}

/// Refuses by name a V-Carve of the stock over an engraved or a stepped part,
/// or over one whose top is not flat or whose winding tells no outside.
/// `top` is the resolved Top of Part Z. The source itself, a stock or a whole
/// model, must tell its outside too (#9200). Each other kind and source passes.
///
/// # Errors
/// The refusal of `machining2d::carving_shape`, and the errors of a mesh that
/// has no section, each with the name of the part.
pub(in crate::operation) fn check(
    world: &World,
    setup: Option<&str>,
    src: Option<&SrcRef>,
    params: &OpParams,
    frame: Option<&TiltedFrame>,
    top: f64,
) -> Result<(), GenError> {
    let (OpParams::VCarve { .. }, Some(source)) = (params, src) else { return Ok(()) };
    match source {
        SrcRef::Stock => judge(world, setup, source, params, frame, top, None)?,
        SrcRef::Entity(_) => {}
        SrcRef::Selection(_) => return Ok(()),
    }
    winding::source_tells_outside(world, setup, source, params, frame, top)
}

/// Whether one of `items` is a pick on the stock of the setup.
pub(in crate::operation) fn on_stock(world: &World, setup: Option<&str>, items: &[GeoSel]) -> bool {
    let stock = crate::setup::stock_entity_name(world, setup);
    items.iter().any(|g| g.entity == stock)
}

/// [`check`] for a V-Carve with a pick on the stock (#9193): `area` is what
/// the picks enclose, and `tool` is the name of the V-bit. Each other kind, and
/// picks on other entities only, pass.
/// No tilted plane comes here: it takes no picks.
///
/// # Errors
/// As [`check`], and a region error of the picked area.
pub(in crate::operation) fn check_picks(
    world: &World,
    setup: Option<&str>,
    items: &[GeoSel],
    params: &OpParams,
    area: &Region,
    tool: &str,
) -> Result<(), GenError> {
    let OpParams::VCarve { top_z, bottom_z, .. } = params else { return Ok(()) };
    if !on_stock(world, setup, items) {
        return Ok(());
    }
    let src = SrcRef::Selection(items.to_vec());
    // The generator refuses a Top that does not resolve.
    let Some(top) = fold_height(world, setup, Some(&src), None, *top_z) else { return Ok(()) };
    let bottom = fold_height(world, setup, Some(&src), None, *bottom_z);
    let tool = model::find_by_name(world, tool).and_then(|e| model::tool_of(world, &e)).filter(|t| t.kind == ToolKind::Taper);
    let cone = tool.zip(bottom).and_then(|(t, b)| CarveCone::of(t.tip_angle, t.diameter, top, b));
    let picked = Picked { whole: area, inner: area.offset(-EDGE)?, cone };
    judge(world, setup, &src, params, None, top, Some(&picked))
}

/// Judges each part that the carve can reach. `picked` is what the picks
/// enclose; without it the whole stock is carved.
fn judge(
    world: &World,
    setup: Option<&str>,
    src: &SrcRef,
    params: &OpParams,
    frame: Option<&TiltedFrame>,
    top: f64,
    picked: Option<&Picked<'_>>,
) -> Result<(), GenError> {
    let OpParams::VCarve { bottom_z, .. } = params else { return Ok(()) };
    let what = if picked.is_some() { "a pick is on the stock" } else { "the source is the stock" };
    let oz = frame.map_or(0.0, |f| f.origin.z);
    let local = |f: Vec<Triangle>| match frame {
        Some(t) => t.local_facets(&f),
        None => f,
    };
    // A height that does not resolve is refused by the generator. Until then
    // each part counts.
    let bottom = fold_height(world, setup, Some(src), frame, *bottom_z).map(|b| b - oz);
    // The solid that the generator cuts: for a carried stock its box.
    let stock = material_of(world, setup, &SrcRef::Stock).ok().and_then(|m| span(&local(m.facets)));
    for (name, e) in parts(world) {
        let Some(facets) = setup_align::facets_in(world, &e, setup).map(local) else { continue };
        let Some(own) = span(&facets) else { continue };
        let under = bottom.is_some_and(|b| own.1[2] <= b + TOUCH);
        let apart = |lo: [f64; 2], hi: [f64; 2]| (0..2).any(|i| own.1[i] <= lo[i] || own.0[i] >= hi[i]);
        let beside = stock.is_some_and(|s| apart([s.0[0], s.0[1]], [s.1[0], s.1[1]]));
        // Picks carve what they enclose, also beside the stock.
        let clear = match picked {
            Some(p) => p.inner.bounds().is_none_or(|(lo, hi)| apart([lo.x, lo.y], [hi.x, hi.y])),
            None => beside,
        };
        if under {
            continue;
        }
        let named = |e: GenError| {
            let place = if beside { "beside" } else { "in" };
            let part = format!("{what}, and the part '{name}' stands {place} it (read with Top at Z {:.3})", (top - oz).min(own.1[2]) + oz);
            match e {
                GenError::Invalid(why) => GenError::Invalid(format!("{part}: {why}")),
                GenError::Model(why) => GenError::Model(format!("{part}: {why}")),
                GenError::Geo(why) => GenError::Invalid(format!("{part}: {why}")),
                other => other,
            }
        };
        if let Some(p) = picked {
            clear_of_land(&facets, p, own.1[2]).map_err(named)?;
        }
        if clear {
            continue;
        }
        let z = (top - oz).min(own.1[2]);
        let bodies = crate::mesh_solids::of(world, &e);
        let judged = match picked {
            Some(p) => under_picks(&facets, &bodies, p, bottom, z),
            None => outline_at(&facets, &bodies, z).and_then(|outline| {
                machining2d::carving_shape(&facets, &outline, z)?;
                flat_top(&facets, bottom, None, LEANS.start, LEANING)?;
                winding::part_tells_outside(&facets, &bodies, bottom, &outline, z)
            }),
        };
        judged.map_err(named)?;
    }
    Ok(())
}

/// Whether the carve down to `bottom` reaches `t`. Each facet counts where
/// Bottom does not resolve.
pub(super) fn over(t: &Triangle, bottom: Option<f64>) -> bool {
    bottom.is_none_or(|b| t.a.z.max(t.b.z).max(t.c.z) > b + TOUCH)
}

/// The section of a part at `z`. None there (a pointed top): each flat floor
/// under it counts.
fn outline_at(facets: &[Triangle], bodies: &[Range<usize>], z: f64) -> Result<Region, GenError> {
    match section(facets, bodies, z) {
        Err(GenError::Empty(_)) => Ok(Region::default()),
        other => other,
    }
}

/// Judges one part under the `picked` area, with Top at `z`. No tilted plane
/// comes here, so the heights are those of the setup.
fn under_picks(
    facets: &[Triangle],
    bodies: &[Range<usize>],
    picked: &Picked<'_>,
    bottom: Option<f64>,
    z: f64,
) -> Result<(), GenError> {
    let area = &picked.inner;
    let land = outline_at(facets, bodies, z - UNDER)?;
    let on_land = !area.intersect(&land)?.is_empty();
    if on_land {
        machining2d::carving_shape(facets, &land, z)?;
    }
    if let Some(floor) = highest_floor(facets, area, bottom, z)? {
        return Err(GenError::Invalid(format!(
            "the picked area has a finished floor at Z {floor:.3}, and Bottom of Part Z is under it, so the V-Carve would cut that floor - set Bottom of Part Z to that floor, or use a model of only the letters as the source"
        )));
    }
    if on_land {
        flat_top(facets, bottom, Some(area), LEANS.start, LEANING)?;
        // Only the rule for the land reads which side is outside: a pick beside
        // the land (the edges of the engraving) carves with any winding.
        return winding::part_tells_outside(facets, bodies, bottom, &land, z);
    }
    // The picks can enclose more than the holes of this part: a letter of a
    // different part, or the ground beside this one. Only a hole has walls of
    // an engraving.
    let filled = filled(&land)?;
    let recess = area.intersect(&filled)?;
    flat_top(facets, bottom, Some(&recess), WALL, LEANING_FLOOR)?;
    flat_top(facets, bottom, Some(&area.difference(&filled)?), LEANS.start, LEANING)?;
    match &picked.cone {
        Some(cone) => clear_of_walls(facets, bottom, &recess, picked.whole, cone),
        None => Ok(()),
    }
}

/// Refuses a steep face in `recess` that the cone cuts (#9229). `whole` is the
/// carved region: its edges say how deep the cone goes.
fn clear_of_walls(facets: &[Triangle], bottom: Option<f64>, recess: &Region, whole: &Region, cone: &CarveCone) -> Result<(), GenError> {
    let steep = facets.iter().filter(|t| leans(t, bottom, LEANS.start));
    match deepest(steep, recess, |f| machining2d::cut_into(f, whole, cone))? {
        Some(deep) => Err(GenError::Invalid(format!(
            "the picked recess has a steep finished face that the V-bit cannot follow, and the V-Carve would cut up to {deep:.2} mm into it - use a V-bit with a wider angle, set Bottom of Part Z above that face, or use a model of only the letters as the source"
        ))),
        None => Ok(()),
    }
}

/// Refuses a part that stands over Top beside the picked area, where the flank
/// of the V-bit cuts it (#9229): the flank goes on over Top. `high` is the
/// highest point of the part. A part that is only in the area is not read here.
fn clear_of_land(facets: &[Triangle], picked: &Picked<'_>, high: f64) -> Result<(), GenError> {
    let Some(cone) = &picked.cone else { return Ok(()) };
    let reach = cone.reach(high);
    if reach <= EDGE {
        return Ok(());
    }
    let ring = picked.whole.offset(reach)?.difference(&picked.whole.offset(EDGE)?)?;
    let over = facets.iter().filter(|t| cone.reach(t.a.z.max(t.b.z).max(t.c.z)) > EDGE);
    match deepest(over, &ring, |f| machining2d::cut_beside(f, picked.whole, cone))? {
        Some(deep) => Err(GenError::Invalid(format!(
            "this part stands over Top of Part Z beside the picked area, and the flank of the V-bit would cut up to {deep:.2} mm into it - set Top of Part Z to the height of the part there, or use a model of only the letters as the source"
        ))),
        None => Ok(()),
    }
}

/// The deepest `cut` into the `faces` that meet `area`. The faces in the box of
/// the area are read first: with no cut there, no face has one, and the slow
/// [`meets`] is not needed.
fn deepest<'a>(
    faces: impl Iterator<Item = &'a Triangle>,
    area: &Region,
    cut: impl Fn(&[Triangle]) -> Result<Option<f64>, GenError>,
) -> Result<Option<f64>, GenError> {
    let Some(bounds) = area.bounds() else { return Ok(None) };
    let near: Vec<Triangle> = faces.filter(|t| in_box(t, bounds)).copied().collect();
    if let Ok(None) = cut(&near) {
        return Ok(None);
    }
    let mut met = Vec::new();
    for t in near {
        if meets(&t, area)? {
            met.push(t);
        }
    }
    cut(&met)
}

/// Whether `t` leans and reaches over `bottom`. `from` is the least share of
/// the normal along Z that counts. Which side of the face is outside is not
/// read: a mesh can be wound the wrong way.
fn leans(t: &Triangle, bottom: Option<f64>, from: f64) -> bool {
    let n = (t.b - t.a).cross(t.c - t.a);
    let len = (n.x * n.x + n.y * n.y + n.z * n.z).sqrt();
    len > 0.0 && (from..LEANS.end).contains(&(n.z.abs() / len)) && over(t, bottom)
}

/// The height of the highest flat face in `area` that is over `bottom` and
/// under `z`. Which side of the face is outside is not read.
fn highest_floor(facets: &[Triangle], area: &Region, bottom: Option<f64>, z: f64) -> Result<Option<f64>, GenError> {
    let mut highest: Option<f64> = None;
    for t in facets {
        let n = (t.b - t.a).cross(t.c - t.a);
        let len = (n.x * n.x + n.y * n.y + n.z * n.z).sqrt();
        let at = t.a.z.max(t.b.z).max(t.c.z);
        let cut = at < z - UNDER && bottom.is_none_or(|b| at > b + TOUCH);
        let flat = len > 0.0 && n.z.abs() >= LEANS.end * len;
        if flat && cut && highest.is_none_or(|h| at > h) && meets(t, area)? {
            highest = Some(at);
        }
    }
    Ok(highest)
}

/// `r` with its holes filled.
fn filled(r: &Region) -> Result<Region, GenError> {
    Ok(Region::union_all(r.loops().iter().filter(|l| l.is_ccw()).cloned().collect())?)
}

/// Refuses with `why` a part with a face that leans over `bottom`, inside
/// `picked` where there are picks. `from` is that of [`leans`].
fn flat_top(facets: &[Triangle], bottom: Option<f64>, picked: Option<&Region>, from: f64, why: &str) -> Result<(), GenError> {
    for t in facets.iter().filter(|t| leans(t, bottom, from)) {
        if picked.map_or(Ok(true), |area| meets(t, area))? {
            return Err(GenError::Invalid(why.into()));
        }
    }
    Ok(())
}

/// Whether the XY shadow of `t` is not wholly beside the box `lo` to `hi`.
fn in_box(t: &Triangle, (lo, hi): (Point2, Point2)) -> bool {
    let (xs, ys) = ([t.a.x, t.b.x, t.c.x], [t.a.y, t.b.y, t.c.y]);
    let apart = |v: [f64; 3], lo: f64, hi: f64| v.iter().all(|x| *x < lo) || v.iter().all(|x| *x > hi);
    !apart(xs, lo.x, hi.x) && !apart(ys, lo.y, hi.y)
}

/// Whether the XY shadow of `t` meets `area`.
fn meets(t: &Triangle, area: &Region) -> Result<bool, GenError> {
    if !area.bounds().is_some_and(|b| in_box(t, b)) {
        return Ok(false);
    }
    // A shadow with no width on the grid covers nothing.
    let Some(shadow) = Loop::convex_hull(&[t.a, t.b, t.c].map(|p| Point2::new(p.x, p.y)))? else { return Ok(false) };
    Ok(!Region::new(vec![shadow])?.intersect(area)?.is_empty())
}

/// The lowest and the highest corner of `facets`.
fn span(facets: &[Triangle]) -> Option<([f64; 3], [f64; 3])> {
    let b = setup_align::bounds(facets.iter().flat_map(|t| [t.a, t.b, t.c]))?;
    Some(([b.min.x, b.min.y, b.min.z], [b.max.x, b.max.y, b.max.z]))
}

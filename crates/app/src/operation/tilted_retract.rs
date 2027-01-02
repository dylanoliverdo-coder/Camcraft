//! #9847: the way out that the post writes after an operation, on a machine
//! whose head tilts. Between two operations and at the program end each
//! shipped post but one sends Z home (`G28`, `G53` or its own word) while the
//! head still has the angle of the operation, and only then turns the head
//! back. No move of the toolpath shows it. So the whole tool, with the
//! spindle nose where the machine states one (#10026), is moved straight up
//! from the last position here, against the part, the stock that stands and
//! the fixtures, and what it meets holds the post.
//!
//! The read is live, never kept with the path: an edit, an undo, a loaded
//! file and a path from before this law all go through it. The Klartext post
//! goes back along the tool (`L M140 MB MAX`), so it is not read.
//!
//! This is the one place that reads the posted way out. The posted way in
//! (#9727) can ask [`last_position`] and `fixture_table_head::up_at_end`.
//!
//! Provenance: our own reading of the lines that our own posts write
//! (`retractHome`, `retractBeforeChange` and `uprightAtEnd` in
//! `assets/posts/fanuc.cps`, the same order in `doosan-dnm.cps`); no vendor
//! material consulted.

use flecs_ecs::prelude::World;

use super::material::GOUGE_TOL;
use super::{Operation, SrcRef};
use crate::cl::Toolpath;
use crate::geometry::{Point3, Triangle};
use crate::machine::Machine;
use crate::model;
use crate::stock_sim::Columns;
use crate::verify::{Cutter, InTheWay, Warning, WayOut};

/// Up on a machine whose table does not turn the part.
const UP: [f64; 3] = [0.0, 0.0, 1.0];
/// A tool closer to the way up than this leaves along itself (the cosine).
const ALONG_ITSELF: f64 = 1.0 - 1e-9;

/// What the posted way out of `op` meets: at most one finding for the part or
/// the stock, and one for the fixtures. `script` is the text of the post when
/// the caller posts through a given one. `found` is what the live read of the
/// path has already.
pub(super) fn judge(world: &World, op_name: &str, op: &Operation, path: &Toolpath, script: Option<&str>, found: &[Warning]) -> Vec<Warning> {
    let machine = crate::machine::of_setup(world, op.setup.as_deref()).1;
    let at = path.len().saturating_sub(1);
    let way = match way_of(world, op, machine.as_ref(), path, script) {
        None => return Vec::new(),
        Some(Ok(way)) => way,
        Some(Err((what, from_z, why))) => return vec![unread(op_name, at, what, from_z, &why)],
    };
    // The first traverse holds the post already for a copy that a cut ahead takes the proof of one part from, and its text has the way
    // out. A higher clearance is none there, so this law does not add it. It speaks when that finding is gone.
    let said = std::cell::LazyCell::new(|| found.iter().any(|w| w.blocks_post() && super::blocks_unread::text(world, op_name, op, w).is_some()));
    let said: &dyn Fn() -> bool = &|| *said;
    let mut met = Vec::new();
    let mut why_not = None;
    match in_metal(world, op_name, op, &way, said) {
        Ok(what) => met.extend(what),
        Err(why) => why_not = Some(why),
    }
    match in_fixture(world, op_name, op, path, &way) {
        Ok(struck) => met.extend(struck.then_some(InTheWay::Fixture)),
        // What is met holds the post by itself.
        Err(why) => why_not = why_not.or_else(|| met.is_empty().then_some(why)),
    }
    // A rotary that states nothing is read as a head: the first repair is the machine file.
    if !met.is_empty() && machine.as_ref().is_some_and(crate::fixture_table_head::unstated) {
        return vec![unread(op_name, at, InTheWay::PoseNotRead, way.tilt_deg(), "a rotary does not state what it turns, and it is read as a head")];
    }
    let raise_clears = !met.is_empty() && raise_clears(world, op_name, op, path, &way, said);
    let mut out: Vec<Warning> = met.into_iter().map(|what| Warning::TiltedRetract { at, what, tilt_deg: way.tilt_deg(), raise_clears }).collect();
    if let Some(why) = why_not {
        out.push(unread(op_name, at, InTheWay::NotJudged, way.tilt_deg(), &why));
    }
    out
}

/// The way up of `op` with the head tilted. `None`: the post makes no such way, or the tool leaves along itself. `Err`: the pose of the
/// head is not known; what is not read, the angle from Z and the reason.
fn way_of(world: &World, op: &Operation, machine: Option<&Machine>, path: &Toolpath, script: Option<&str>) -> Option<Result<WayOut, (InTheWay, f64, String)>> {
    let setup = op.setup.as_deref();
    let (tip, axis) = last_position(path)?;
    if crate::part_in_spindle::work_kind(world, setup) != crate::machine::Kind::Mill || super::first_traverse_entry::at_axis_top(world, setup, script) {
        return None;
    }
    // Only a stated proof that the work tilts, and no head, clears a machine:
    // there the tool is upright on the machine and Z goes along it.
    if machine.is_some_and(|m| super::first_traverse_table::work_tilts(&m.axes)) {
        return None;
    }
    let up = match machine.map_or(Ok(UP), |m| crate::fixture_table_head::up_at_end(m, path)) {
        Ok(up) => up,
        Err((what, why)) => return Some(Err((what, WayOut { tip, axis, up: UP, nose: None }.tilt_deg(), why))),
    };
    let along = axis.iter().zip(up).map(|(a, u)| a * u).sum::<f64>() >= ALONG_ITSELF;
    let nose = crate::fixture_struck::housing_of(machine);
    (!along).then_some(Ok(WayOut { tip, axis, up, nose }))
}

/// Does this law read a way up of `op` with the head tilted? The coverage line names the nose that is not read for such a one only (#10026).
pub(crate) fn reads_way_up(world: &World, op: &Operation, path: &Toolpath) -> bool {
    let machine = crate::machine::of_setup(world, op.setup.as_deref()).1;
    matches!(way_of(world, op, machine.as_ref(), path, None), Some(Ok(_)))
}

/// Is a larger clearance height a way round? The same way up is read from further out along the tool, by up to the size of the
/// work. The tool goes out from under it by the sine of its angle: near 180 degrees that is almost nothing, and it goes down.
fn raise_clears(world: &World, op_name: &str, op: &Operation, path: &Toolpath, way: &WayOut, said: &dyn Fn() -> bool) -> bool {
    let setup = op.setup.as_deref();
    let stock = crate::setup_stock::effective_stock_facets(world, setup).unwrap_or_default();
    let part = finished_part(world, op).unwrap_or_default();
    let Some(b) = crate::setup_align::bounds(stock.iter().chain(&part).flat_map(|t| [t.a, t.b, t.c])) else { return false };
    let size = (b.max.x - b.min.x).hypot(b.max.y - b.min.y).hypot(b.max.z - b.min.z);
    [0.25, 0.5, 1.0].iter().map(|k| way.axis.map(|a| a * k * size)).any(|out| {
        let from = WayOut { tip: moved(way.tip, out), ..*way };
        in_metal(world, op_name, op, &from, said) == Ok(None) && in_fixture(world, op_name, op, path, &from) == Ok(false)
    })
}

/// The way out is not known to be clear. `what` says which repair helps (no
/// clearance height does), and the log says why.
fn unread(op_name: &str, at: usize, what: InTheWay, tilt_deg: f64, why: &str) -> Warning {
    tracing::warn!(op = %op_name, "the posted way out cannot be judged: {why}");
    Warning::TiltedRetract { at, what, tilt_deg, raise_clears: false }
}

/// Where the tool stands when the last move of `path` ends, and the angle that
/// it has there: a move with no axis keeps the one before it. `None` for a path
/// that never leans.
pub(super) fn last_position(path: &Toolpath) -> Option<(Point3, [f64; 3])> {
    let axis = path.moves.iter().rev().find_map(|m| m.axis).and_then(crate::cl::normalize_axis)?;
    let leans = path.moves.iter().any(|m| m.axis.is_some_and(|a| !crate::cl::is_vertical(&a)));
    path.moves.last().filter(|_| leans).map(|m| (m.to, axis))
}

/// The tool as the solid law reads it: its own tip, its drawn neck and body.
pub(super) fn cutter_of(world: &World, op: &Operation) -> Result<Cutter, String> {
    let entity = model::find_by_name(world, &op.tool).ok_or("the tool is gone")?;
    let tool = model::tool_of(world, &entity).ok_or("the tool is gone")?;
    let stored = tool.geom();
    let neck = crate::tool_cutter::neck_of(world, &entity, &tool);
    let (tool, body) = crate::tool_body::judged(world, &entity, tool)?;
    let tool = super::planned_tool(tool, &op.params);
    let neck = camcraft_tools::neck::shank_with_body(&stored, body.as_ref(), neck);
    let geom = tool.geom();
    let stack = crate::tool_body::stack(&geom, body.as_ref()).with_neck(neck);
    Ok(Cutter::judged(&geom, Some(Cutter::of(&tool).with_body(&geom, &stack))))
}

/// The part or the stock that the way up meets. `said`: the post is held already for a block that only a copy shows.
fn in_metal(world: &World, op_name: &str, op: &Operation, way: &WayOut, said: &dyn Fn() -> bool) -> Result<Option<InTheWay>, String> {
    const NO_READ: &str = "the shape of the part or of the stock cannot be read";
    let setup = op.setup.as_deref();
    let cutter = cutter_of(world, op)?;
    // A mesh that is coarser than promised gives no allowance back.
    let allow = (GOUGE_TOL - super::material::judged_excess(world, setup, &op.src)).max(0.0);
    let part = finished_part(world, op)?;
    if !part.is_empty() && way.meets(&part, &cutter, allow).ok_or(NO_READ)? {
        return Ok(Some(InTheWay::Part));
    }
    let carried = super::carried_stock::judged(world, op_name, setup, cutter.radius).map_err(|e| e.to_string())?;
    // The copies of a folder on one plate show no second plate, as for the first traverse.
    let blocks = super::blocks_beside::apart(world, op_name, setup, carried.stock.as_ref())?;
    let own = match carried.stock {
        Some((facets, _)) => Some(facets),
        None => crate::setup_stock::effective_stock_facets(world, setup),
    };
    let own = own.map(|mesh| super::round_top::declared(world, setup, Some(&mesh), &op.src, &[]).map_or(mesh, |bar| bar.solid()));
    // Each place of a pattern folder leaves its own block, and can meet each other one.
    let places = crate::rest::places(world, op_name);
    let on = |at: &[[f64; 3]]| -> Result<bool, String> {
        let Some(own) = &own else { return Ok(false) };
        for p in &places {
            for b in at {
                let from = WayOut { tip: moved(way.tip, [p[0] - b[0], p[1] - b[1], p[2] - b[2]]), ..*way };
                if in_stock(&from, own, &cutter, allow).ok_or(NO_READ)? {
                    return Ok(true);
                }
            }
        }
        Ok(false)
    };
    let raw = on(&[[0.0; 3]])? || (on(&blocks)? && !said());
    let floor = lowest(own.iter().flatten().flat_map(|t| [t.a, t.b, t.c]));
    let alone = blocks.is_empty() && places == [[0.0; 3]];
    if raw && !(alone && !carried.distrust_prior && cut_away(world, op_name, setup, way, (&cutter, allow, floor))) {
        return Ok(Some(InTheWay::Stock));
    }
    let standing = super::standing_top::corners(world, op_name, setup);
    if let Some(block) = box_round(&standing) {
        let floor = lowest(standing.iter().copied());
        for p in &places {
            let from = WayOut { tip: moved(way.tip, *p), ..*way };
            if in_stock(&from, &block, &cutter, allow).ok_or(NO_READ)? && !(alone && standing_clear(world, op_name, setup, way, (&cutter, allow, floor))) {
                return Ok(Some(InTheWay::Stock));
            }
        }
    }
    Ok(None)
}

/// Does the way up go into the uncut `stock`? A tool that points down and is
/// in the uncut stock already stands where the program cut before, and this law
/// leaves that place to the laws of the path. They hold it also where stock
/// stands over the tool: `first_traverse_low` where a 3+2 clearance is under the
/// stock top along the tool, and `rapid_in_stock` where a rapid is in the stock
/// (pinned in `tilted_way_out`). The law that reads the spindle nose
/// against the stock ([`super::nose_in_stock`]) leaves a leaning tool out, so the nose is always read here.
fn in_stock(way: &WayOut, stock: &[Triangle], cutter: &Cutter, allow: f64) -> Option<bool> {
    if way.nose_meets(stock, cutter, allow)? {
        return Some(true);
    }
    // The nose is clear: only the tool is left to read.
    if !(WayOut { nose: None, ..*way }).meets(stock, cutter, allow)? {
        return Some(false);
    }
    Some(way.tilt_deg() > 90.0 + 1e-6 || !way.stands_in(stock, cutter, allow)?)
}

/// The cuts ahead in the program took the stock over the tool away. Only a
/// grid that can be read proves it, on a machine whose up is the grid's. A cut that
/// is not in the program clears nothing ([`crate::rest::posted_plan`]).
fn cut_away(world: &World, op_name: &str, setup: Option<&str>, way: &WayOut, (cutter, allow, floor): (&Cutter, f64, f64)) -> bool {
    let plan = crate::rest::posted_plan(world, op_name, setup, cutter.radius).ok().flatten();
    let grid = plan.and_then(|plan| plan.simulate_sure().ok());
    way.up == UP && grid.is_some_and(|grid| !way.meets_columns(&Columns::of_grid(&grid), floor, cutter, allow))
}

/// [`cut_away`] for the stock that stands round a setup in the hold of the one before (#9164).
/// Its walk reads the program that posts, with no suppressed operation.
fn standing_clear(world: &World, op_name: &str, setup: Option<&str>, way: &WayOut, (cutter, allow, floor): (&Cutter, f64, f64)) -> bool {
    let grid = crate::rest::standing_stock(world, op_name, setup, cutter.radius, crate::stock_sim::TiltRead::Covering);
    way.up == UP && matches!(grid, Ok(Some(grid)) if !way.meets_columns(&Columns::of_grid(&grid), floor, cutter, allow))
}

/// The facets of the models that the operation cuts; none where it cuts the stock.
pub(super) fn finished_part(world: &World, op: &Operation) -> Result<Vec<Triangle>, String> {
    let setup = op.setup.as_deref();
    let stock = crate::setup_stock::effective_stock_entity_name(world, setup);
    let is_stock = |name: &str| stock.as_deref() == Some(name) || name == crate::setup::stock_entity_name(world, setup);
    let src = match &op.src {
        SrcRef::Stock => return Ok(Vec::new()),
        SrcRef::Entity(name) if is_stock(name) => return Ok(Vec::new()),
        SrcRef::Entity(_) => op.src.clone(),
        SrcRef::Selection(items) => {
            let parts: Vec<_> = items.iter().filter(|g| !is_stock(&g.entity)).cloned().collect();
            if parts.is_empty() {
                return Ok(Vec::new());
            }
            SrcRef::Selection(parts)
        }
    };
    super::material::judged_material(world, setup, &src).map(|m| m.facets).map_err(|e| e.to_string())
}

/// Does the way up meet a clamp, a vice or the table? The fixture law of the
/// post gate reads it as one more rapid of the operation.
fn in_fixture(world: &World, op_name: &str, op: &Operation, path: &Toolpath, way: &WayOut) -> Result<bool, String> {
    let setup = op.setup.as_deref();
    let (turning, fixed) = crate::fixture::workholding_for(world, setup);
    if turning.is_empty() && fixed.is_empty() {
        return Ok(false);
    }
    let corners = turning.iter().chain(&fixed).flat_map(|b| [b.min, b.max]);
    let mut rise = way.path(way.over(corners, &cutter_of(world, op)?));
    // A table that turned under the head: the angles come from the whole path.
    if way.up != UP {
        rise = Toolpath::new(path.moves.iter().chain(&rise.moves).copied().collect());
    }
    let last = rise.len().saturating_sub(1);
    let meshes = crate::fixture::meshes_for(world, setup);
    for p in crate::rest::places(world, op_name) {
        let mut there = rise.clone();
        for m in &mut there.moves {
            (m.from, m.to) = (moved(m.from, p), moved(m.to, p));
        }
        let hits = crate::fixture_struck::op_hits_at(world, None, op, &there, &turning, &fixed, &meshes)?;
        if hits.iter().any(|w| matches!(w, Warning::FixtureHit { at, .. } if *at == last)) {
            return Ok(true);
        }
    }
    Ok(false)
}

pub(super) fn moved(p: Point3, v: [f64; 3]) -> Point3 {
    Point3::new(p.x + v[0], p.y + v[1], p.z + v[2])
}

/// The lowest Z of `points`: a column of the stock that is cut down to it is empty.
fn lowest(points: impl Iterator<Item = Point3>) -> f64 {
    points.map(|p| p.z).fold(f64::INFINITY, f64::min)
}

/// The box round `points`; `None` for no point.
fn box_round(points: &[Point3]) -> Option<Vec<Triangle>> {
    let first = *points.first()?;
    let (lo, hi) = points.iter().fold((first, first), |(lo, hi), p| {
        (Point3::new(lo.x.min(p.x), lo.y.min(p.y), lo.z.min(p.z)), Point3::new(hi.x.max(p.x), hi.y.max(p.y), hi.z.max(p.z)))
    });
    Some(crate::geometry::cube(lo, hi).facets.to_vec())
}

#[cfg(test)]
#[path = "tilted_retract_tests.rs"]
mod tests;

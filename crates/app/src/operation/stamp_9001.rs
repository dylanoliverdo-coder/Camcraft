//! The scoped salt of #9001 and #9049. The shank and the holder on a lateral rapid are
//! now read against the standing stock. A cache made before can hold such a
//! rapid with a clean verdict, so it reads Stale once and cannot post. The law
//! reads only a shank or a holder that is wider than the cutter. So an op whose
//! first such band is at or over the stock top at the lowest tip height never
//! had one in question, and it keeps its stamp. The lowest tip height is the lower plane of an upright
//! Drill's rapids, the bottom of each other kind, and the bottom of the stock
//! where a kind states none. A fine bore shifts off the wall by a rapid at the
//! bottom of its hole, so it is always salted. A 3+2 op is measured along its tool axis, as
//! generate measures it. The law reads the tip lower by the excess of a coarse
//! model, and so does this rule. A round stock is read to its true circle (#9258),
//! so an op on one reads Stale once more. An op whose heights, tool or stock can not be read is
//! salted. The modes that the law does not read keep their stamp.
//! Provenance: our own staleness design (`stamp`, the #3704 law, the #8825
//! pattern); no vendor material.

use std::hash::Hasher;

use flecs_ecs::prelude::World;

use super::{OpParams, SrcRef};
use crate::geometry::{Point3, Triangle};
use crate::verify::Mode;

/// Whether this op can hold a rapid that #9001 judges.
fn applies(world: &World, tool_name: &str, setup: Option<&str>, src: &SrcRef, params: &OpParams, round: Option<&[Triangle]>) -> bool {
    if matches!(params.kind().info().mode, Mode::Undercut | Mode::Radial | Mode::Rotary | Mode::Revolve) {
        return false;
    }
    let reach = first_wide(world, tool_name).zip(lowest_and_top(world, setup, src, params));
    // The true top of a round that does not stand upright is over its mesh.
    let along = params.tilt().and_then(|t| t.frame());
    let reach = reach.map(|(above, (low, top))| {
        let z = |p: Point3| along.as_ref().map_or(p.z, |f| f.z_local(p) + f.origin.z);
        (above, (low, round.into_iter().flatten().flat_map(|t| [t.a, t.b, t.c]).map(z).fold(top, f64::max)))
    });
    // A number that is not finite proves nothing: salted.
    let excess = super::material::judged_excess(world, setup, src).max(0.0);
    !reach.is_some_and(|(above, (low, top))| low - excess + above >= top)
}

/// How far over the tip the first shank or holder band starts that is wider
/// than the cutter, as the law reads it; infinite when the tool has none. A
/// tool with a drawn neck or body is read from the end of its flutes, under
/// which no band starts. `None`: a height that is no number.
fn first_wide(world: &World, tool_name: &str) -> Option<f64> {
    let entity = crate::model::find_by_name(world, tool_name)?;
    let tool = crate::model::tool_of(world, &entity)?;
    if !crate::tool_cutter::neck_of(world, &entity, &tool).is_empty() || crate::tool_body::body_of(world, &entity).is_some() {
        return Some(tool.flute_len);
    }
    let bands = crate::verify::wide_bands(&tool.geom(), None, 0.0);
    bands.iter().all(|(above, _)| above.is_finite()).then(|| bands.iter().map(|&(above, _)| above).fold(f64::INFINITY, f64::min))
}

/// The lowest height that a rapid's tip can have, and the highest that the
/// stock or the part stands, both along the op's tool axis.
pub(super) fn lowest_and_top(world: &World, setup: Option<&str>, src: &SrcRef, params: &OpParams) -> Option<(f64, f64)> {
    let frame = match params.tilt() {
        Some(t) => Some(t.frame()?),
        None => None,
    };
    let boxes = super::stamp_8959::judged_boxes(world, setup, src)?;
    // `resolve_params_folded` reads a height as `z_local + origin.z`.
    let along = |p: Point3| frame.as_ref().map_or(p.z, |f| f.z_local(p) + f.origin.z);
    let corners = boxes.iter().flat_map(|(lo, hi)| {
        [lo.x, hi.x].into_iter().flat_map(move |x| [lo.y, hi.y].into_iter().flat_map(move |y| [lo.z, hi.z].map(|z| Point3::new(x, y, z))))
    });
    let (floor, top) = corners.map(along).fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), z| (lo.min(z), hi.max(z)));
    let hl = super::resolve_params_folded(world, setup, Some(src), params, frame.as_ref()).ok()?;
    let low = match params {
        // Its shift off the wall is a rapid at the hole's bottom, whatever the
        // Retract is: no plane bounds it, so it is salted.
        OpParams::Drill { cycle: crate::drilling::CycleChoice::FineBore { .. }, .. } => return None,
        OpParams::Drill { cross, .. } if cross.is_empty() => hl.retract.map_or(hl.clearance, |r| r.min(hl.clearance)),
        _ => hl.bottom.unwrap_or(floor),
    };
    (low.is_finite() && top.is_finite()).then_some((low, top))
}

/// #9281, #9319: a member of a folder that is posted at more than its own place is read at each copy, on the stock that the program ahead
/// leaves there. Each other operation writes nothing here, so a project without a pattern folder keeps its stamps. `true` for a member.
fn write_copies(world: &World, op_name: &str, setup: Option<&str>, places: &[[f64; 3]], h: &mut std::hash::DefaultHasher) -> bool {
    let copies = places != [[0.0; 3]];
    if copies && !skip_salt() {
        h.write(b"each-rapid-at-each-copy-9281");
        // Stock that is thinner than a column, and a part with a hollow, are read since then.
        h.write(b"thin-stock-at-a-copy-9331");
        // The shank and the holder on a feed are read since then.
        h.write(b"each-feed-at-each-copy-9342");
        places.iter().flatten().for_each(|v| h.write_u64(v.to_bits()));
        crate::rest::write_ahead(world, op_name, setup, h);
    }
    copies
}

/// What `rest::blocks_of_others_at` gives: each place, and what proves that it is on the first part; or why the program ahead is refused.
type Shown = Result<Vec<([f64; 3], crate::rest::Proof)>, String>;

fn shown(world: &World, op_name: &str, setup: Option<&str>) -> Shown {
    crate::rest::blocks_of_others_at(world, op_name, setup)
}

/// #9280: the blocks that only another folder shows. An operation in no folder is read beside them too, so it takes the program
/// ahead into its stamp as a member does (`copies`: [`write_copies`] did it). #9377: the first traverse of each milling kind goes over
/// them, a rotary one too. No law reads them for a turning kind.
///
/// #9402: seen along a tilted tool, two blocks that only touch could count as one, at each pitch. So each such path reads Stale once.
fn write_shown(world: &World, op_name: &str, setup: Option<&str>, (params, others): (&OpParams, &Shown), copies: bool, h: &mut std::hash::DefaultHasher) {
    let leans = params.tilt().is_some_and(|t| t.frame().is_none_or(|f| !f.is_upright()));
    if leans && !skip_salt() && (copies || *others != Ok(Vec::new())) {
        h.write(b"blocks-that-touch-along-a-tilted-tool-9402");
        h.write_u64(crate::rest::pitch_stretch(world).to_bits());
    }
    if skip_salt() || *others == Ok(Vec::new()) || params.kind().info().mode == Mode::Revolve {
        return;
    }
    h.write(b"blocks-of-other-folders-9377");
    h.write(b"thin-stock-at-a-copy-9331"); // Thin stock of such a block is read too.
    h.write(b"feeds-beside-blocks-of-other-folders-9342"); // The shank and the holder on a feed beside such a block too.
    for (v, proof) in others.iter().flatten() {
        v.iter().for_each(|v| h.write_u64(v.to_bits()));
        h.write_u8(*proof as u8);
    }
    if !copies {
        crate::rest::write_ahead(world, op_name, setup, h);
    }
}

/// Write the salt into `h` where [`applies`] holds.
pub(in crate::operation) fn write(
    world: &World,
    (op_name, tool_name): (&str, &str),
    setup: Option<&str>,
    src: &SrcRef,
    params: &OpParams,
    h: &mut std::hash::DefaultHasher,
) {
    let places = crate::rest::places(world, op_name);
    let copies = write_copies(world, op_name, setup, &places, h);
    if copies {
        super::stamp_9871::write(world, op_name, setup, src, h); // #9871: a rounded pitch between two finished parts
    }
    let others = shown(world, op_name, setup);
    write_shown(world, op_name, setup, (params, &others), copies, h);
    // #9347: a feed straight down of a tool that does not cut at its centre. It is read at each copy, and beside a block of another folder.
    let beside = copies || others != Ok(Vec::new());
    super::stamp_9347::write(world, tool_name, params, beside, h);
    let round = super::round_cover::of(world, setup, src);
    let judged = applies(world, tool_name, setup, src, params, round.as_deref());
    super::stamp_9059::write(world, tool_name, params, judged || beside, h); // #9059: the first reading of a boring bar with a nose radius
    super::stamp_9814::write(world, tool_name, setup, src, params, beside, h); // #9814, #9822: the neck, the shank and the holder in stock on a Trace or an Engrave
    if !skip_salt() && judged {
        // #9049 changed the text: a verdict of the law before it can miss a
        // contact at the corner of a cell.
        h.write(b"rapid-stack-standing-stock-9049");
        // #9350: a verdict before it can miss metal between two slices.
        if !skip_shadow() && !super::prism_stock::along_the_tool(world, setup, params) {
            h.write(b"rapid-stack-each-facet-9350");
        }
        // #9258: a verdict on a round before it can miss metal past the mesh.
        if round.is_some() && !skip_round() {
            h.write(b"rapid-stack-true-round-9258");
        }
        // #9212: the stock is read as each copy of a pattern folder has it.
        if copies {
            places.iter().flatten().for_each(|v| h.write_u64(v.to_bits()));
        }
    }
}

#[cfg(test)]
thread_local! {
    /// Test seam: digest as a document saved before the salt did.
    static SKIP_RAPID_STACK_SALT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// The same for the salt of #9258 alone.
    static SKIP_ROUND_SALT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// The same for the word of #9350 alone.
    static SKIP_SHADOW_SALT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

#[cfg(test)]
fn skip_salt() -> bool {
    SKIP_RAPID_STACK_SALT.with(std::cell::Cell::get)
}

#[cfg(test)]
fn skip_round() -> bool {
    SKIP_ROUND_SALT.with(std::cell::Cell::get)
}

#[cfg(not(test))]
const fn skip_round() -> bool {
    false
}

#[cfg(not(test))]
const fn skip_salt() -> bool {
    false
}

#[cfg(test)]
fn skip_shadow() -> bool {
    SKIP_SHADOW_SALT.with(std::cell::Cell::get)
}

#[cfg(not(test))]
const fn skip_shadow() -> bool {
    false
}

#[cfg(test)]
#[path = "stamp_9001_tests.rs"]
mod tests;

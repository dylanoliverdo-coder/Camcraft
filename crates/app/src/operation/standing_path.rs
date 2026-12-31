//! The paths of a setup against the stock that stands beside its own block
//! (#9175).
//!
//! A setup with "Its own stock" in the same hold is entered by a clip: inside
//! its block nothing stands above the block's top, and outside it the stock of
//! the setups before stands to its old height. The laws of generation read the
//! own block only. So a rapid beside the block could go into 40 mm of stock,
//! and the post said nothing.
//!
//! ## The laws here
//!
//! - **Read at each post**, against the paths as they are cached, so a path of
//!   an older file is read too. No stamp changes.
//! - **By columns, with the own cuts.** The operations of the setup cut the
//!   standing stock in program order, move by move, with the atom of the
//!   program sim: each pass of a counterbore, the core of a thread. A move is judged against what the moves before it left.
//! - **A rapid** may take nothing away, and a probe only in the touch itself.
//! - **A feed** may take away stock up to the top that the operation (or the
//!   setup's own block) states. Stock above that is not in its plan.
//! - **The shank and the holder** may touch no column that stands.
//! - **A setup that takes what a clipped setup leaves** is judged too, against
//!   the block that its stock begins on ([`super::standing_way`]).
//! - **A block that the program only probes** stands uncut (#9220). A path is
//!   judged against it and against the stock of the program sim, each by itself.
//! - **Each copy of a pattern folder** is judged and cut at its place, in the
//!   order that the post writes, with the rapids that link the copies of one
//!   section. A copy that is switched off is neither (#9210).
//! - **What cannot be read is held by name**: a tilted tool that comes to a
//!   standing column, a rotary path below the top of the standing stock, and
//!   standing stock that no carry can give.
//!
//! Not judged here: turning operations and a stock that turning left (the
//! program sim names both as not judged), and jets, torches, wires and sinker
//! electrodes.
//!
//! Provenance: our own design (`docs/decisions/9175-standing-stock-path.md`)
//! over the column model of the program sim; no vendor material consulted.

use flecs_ecs::prelude::{Entity, World};

use crate::cl::transform::copies;
use crate::cl::{Move, MoveKind, Toolpath};
use crate::model;
use crate::posting::pattern::{copy_name, placed_sections};
use super::standing_way::{own_block, stocks};
use crate::stock_sim::{Backend, Cut, Dexel, Planned, Rim, RimPass, RimTool, cut_of, plan_ops};
use camcraft_tools::holder_profile::HolderBand;

/// Two heights nearer than this are one height.
const TOL: f64 = 1e-3;

/// The way out that each refusal ends with.
const WAY_OUT: &str = "raise the clearance above that stock, let the setup take what the setup before it leaves, or make its own stock cover it";

/// The refusals of the program: at most one for each operation, and for each
/// copy of it in a pattern folder.
#[must_use]
pub fn problems(world: &World) -> Vec<String> {
    let mut out = Vec::new();
    by_setup(world, |before, ops, setup| of_setup(world, before, ops, setup, &mut out));
    out.into_iter().map(|met| format!("operation {}: {} - {WAY_OUT}", met.label, met.why)).collect()
}

/// What an operation meets.
pub(super) struct Met {
    pub(super) op: String,
    /// The operation, and its copy in a pattern folder.
    pub(super) label: String,
    pub(super) why: String,
}

/// Reads the operations of the program that follow each other in one setup, with
/// those before them.
pub(super) fn by_setup(world: &World, mut read: impl FnMut(&[(String, Entity)], &[(String, Entity)], Option<&str>)) {
    let Ok(ops) = crate::posting::program_ops(world) else {
        return; // program_ops' own refusal holds the post
    };
    let setup_of = |e: &Entity| crate::program_entry::effective_setup(world, e);
    let mut start = 0;
    while start < ops.len() {
        let setup = setup_of(&ops[start].1);
        let end = ops[start..].iter().position(|(_, e)| setup_of(e) != setup).map_or(ops.len(), |n| start + n);
        if start > 0 || setup.is_some() {
            // The columns of the program sim, whichever engine the thread runs.
            crate::stock_sim::with_carry_engine(Backend::Column, || {
                read(&ops[..start], &ops[start..end], setup.as_deref());
            });
        }
        start = end;
    }
}

/// The rapids and the probe moves that go into `stock`, the block of a setup with no
/// operation (#9357). No other move, and nothing that cannot be judged.
pub(super) fn into_block(world: &World, before: &[(String, Entity)], ops: &[(String, Entity)], setup: &str, stock: &Dexel) -> Vec<Met> {
    let mut out = Vec::new();
    if is_mill(world, Some(setup)) {
        against(world, before, ops, Some(setup), std::slice::from_ref(stock), Voice::Note, &mut out);
    }
    out
}

fn is_mill(world: &World, setup: Option<&str>) -> bool {
    use crate::machine::Kind;
    matches!(crate::part_in_spindle::work_kind(world, setup), Kind::Mill | Kind::MillTurn)
}

fn of_setup(world: &World, before: &[(String, Entity)], ops: &[(String, Entity)], setup: Option<&str>, out: &mut Vec<Met>) {
    if !is_mill(world, setup) {
        return;
    }
    let Some((first, _)) = ops.first() else { return };
    let standing = match stocks(world, first, before, setup) {
        Ok(standing) => standing,
        Err(why) => {
            out.push(met(first, first.clone(), format!("the stock that the setup before leaves beside this setup's own stock cannot be read ({why})")));
            return;
        }
    };
    against(world, before, ops, setup, &standing, Voice::Hold, out);
}

fn met(op: &str, label: String, why: String) -> Met {
    Met { op: op.to_owned(), label, why }
}

/// The paths of `ops` against each stock of `standing`.
fn against(world: &World, before: &[(String, Entity)], ops: &[(String, Entity)], setup: Option<&str>, standing: &[Dexel], voice: Voice, out: &mut Vec<Met>) {
    let Some((first, _)) = ops.first() else { return };
    let radius = ops.iter().filter_map(|(_, e)| tool_radius(world, e)).fold(f64::INFINITY, f64::min);
    let rim = |stock| own_block(world, before, setup, stock, radius).and_then(|(own, top)| Rim::new(stock, own, top, radius).map_err(|e| e.to_string()));
    let mut rims: Vec<Rim> = match standing.iter().filter_map(|stock| rim(stock).transpose()).collect() {
        Ok(rims) => rims,
        Err(why) => {
            if voice == Voice::Hold {
                out.push(met(first, first.clone(), format!("the stock beside this setup's own stock cannot be judged ({why})")));
            }
            return;
        }
    };
    if rims.is_empty() {
        return;
    }
    for (name, e, shifts) in placed_sections(world, ops) {
        of_section(world, (&name, &e), &shifts, setup, &mut rims, voice, out);
    }
}

/// One posted section: the operation at each of its places, and the rapids from
/// one place to the next.
fn of_section(world: &World, (name, e): (&str, &Entity), shifts: &[[f64; 3]], setup: Option<&str>, rims: &mut [Rim], voice: Voice, out: &mut Vec<Met>) {
    let (Some(op), Some(cache)) = (model::operation_of(world, e), model::toolpath_of(world, e)) else { return };
    // The plane of the post's own links. Where it cannot be read the post is refused.
    let plane = super::resolve_params(world, setup, Some(&op.src), &op.params).map_or(0.0, |hs| hs.clearance);
    let mut before = None;
    for shift in shifts {
        // Read for a refusal only: it goes through all the copies of the folder.
        let at = || copy_name(world, name, *shift).map_or_else(|| name.to_owned(), |copy| format!("{name} {copy}"));
        let moved = (*shift != [0.0; 3]).then(|| copies(&cache.path, &[*shift], plane));
        let path = match &moved {
            None => &cache.path,
            Some(Ok(path)) => path,
            Some(Err(why)) => {
                if voice == Voice::Hold {
                    out.push(met(name, at(), format!("it cannot be judged against the stock beside this setup's own stock ({why})")));
                }
                continue;
            }
        };
        // The post joins the two copies in the same way.
        let joined = before.and_then(|b| copies(&cache.path, &[b, *shift], plane).ok()).map_or_else(Vec::new, |p| p.moves);
        let n = path.moves.len();
        let links = joined.get(n..joined.len().saturating_sub(n)).unwrap_or_default();
        // Each stock loses the cut of the operation, also after a refusal.
        let found: Vec<String> = rims.iter_mut().filter_map(|rim| of_operation(world, (name, e), (links, path), setup, rim, voice)).collect();
        if let Some(why) = found.first() {
            out.push(met(name, at(), why.clone()));
        }
        before = Some(*shift);
    }
}

/// The passes that the program sim cuts for one operation, over the tip at
/// `tip`; none for an undercut, which cuts no column.
fn passes_of(planned: &[Planned], tip: f64) -> Vec<RimPass> {
    let cuts = planned.iter().filter(|p| p.undercut.is_none());
    cuts.map(|p| {
        let up = p.moves.first().map_or(0.0, |m| m.from.z - tip);
        RimPass { radius: p.radius, up, ball: p.ball, cone: p.cone, corner: p.corner, drill: p.drill }
    })
    .collect()
}

fn tool_radius(world: &World, e: &Entity) -> Option<f64> {
    let op = model::operation_of(world, e)?;
    let tool = model::tool_of(world, &model::find_by_name(world, &op.tool)?)?;
    Some(tool.diameter * 0.5).filter(|r| r.is_finite() && *r > 0.0)
}

/// The first move that the standing stock refuses, of the operation on `path` and
/// of the `links` to it. The cuts of both are in `rim` when this returns.
fn of_operation(world: &World, (name, e): (&str, &Entity), (links, path): (&[Move], &Toolpath), setup: Option<&str>, rim: &mut Rim, voice: Voice) -> Option<String> {
    let op = model::operation_of(world, e)?;
    let probe = match cut_of(world, &op) {
        Cut::NotCounted => return None,
        Cut::Nothing => true,
        Cut::Counted => false,
    };
    let (tool, body, _, neck) = match super::tool_gate::job_tool(world, &op) {
        Ok(t) => t,
        Err(_) if voice == Voice::Note => return None,
        Err(why) => return Some(format!("its tool cannot be judged against the stock beside this setup's own stock ({why})")),
    };
    let geom = tool.geom();
    let stack = crate::tool_body::stack(&geom, body.as_ref()).with_neck(neck);
    let mut bands = stack.shank_bands(&geom);
    bands.extend(stack.bands.iter().copied());
    bands.retain(|b| b.len > 0.0 && b.r > 0.0);
    let planned = match plan_ops(world, &[(name.to_owned(), *e)]) {
        Ok(p) => p,
        Err(_) if voice == Voice::Note => return None,
        Err(why) => return Some(format!("its cut cannot be judged against the stock beside this setup's own stock ({why})")),
    };
    if planned.iter().any(|p| p.lathe.is_some() || p.electrode.is_some()) {
        return None;
    }
    let moves = &path.moves;
    if voice == Voice::Note && (!path.is_prismatic() || planned.iter().any(|p| p.rotary.is_some()) || moves.iter().any(|m| m.rotary.is_some())) {
        return None;
    }
    if planned.iter().any(|p| p.rotary.is_some()) || moves.iter().any(|m| m.rotary.is_some()) {
        // The part turns, and the standing stock with it.
        let low = moves.iter().map(|m| lowest(m, &bands)).fold(f64::INFINITY, f64::min);
        return (low < rim.top() - TOL).then(|| {
            format!("a rotary path goes to {}, below the stock that the setup before leaves standing to {} beside this setup's own stock, and cannot be judged against it", z(low), z(rim.top()))
        });
    }
    if !path.is_prismatic() {
        bands.push(HolderBand { above: 0.0, len: geom.flute_len.max(0.0), r: tool.diameter * 0.5 });
        return match rim.leans_into(path, &bands) {
            Ok(met) => met.and_then(|(i, top)| moves.get(i).map(|m| {
                format!("the tilted tool comes, in move {i} at {}, to stock that the setup before leaves standing to {} beside this setup's own stock, and cannot be judged against it", z(m.from.z.min(m.to.z)), z(top))
            })),
            Err(why) => Some(format!("its tilted path cannot be judged against the stock beside this setup's own stock ({why})")),
        };
    }
    let radius = tool.diameter * 0.5;
    let wide = super::thread_op::sim_radius(&tool, &op.params).is_ok_and(|core| core < radius - TOL);
    let passes = passes_of(&planned, moves.first().map_or(0.0, |m| m.from.z));
    let tool = RimTool { passes, radius, wide, bands };
    let own_top = crate::setup_stock::effective_stock_aabb(world, setup).map_or(f64::NEG_INFINITY, |b| b.max.z);
    let stated = super::resolve_params_folded(world, setup, Some(&op.src), &op.params, None).ok().and_then(|hs| hs.face_top.or(hs.top));
    let plan_top = stated.map_or(own_top, |t| t.max(own_top));
    let mut found = None;
    let links = links.iter().map(|m| (None, m));
    for (i, m) in links.chain(moves.iter().enumerate().map(|(i, m)| (Some(i), m))) {
        let hit = match rim.take(m, &tool) {
            Ok(hit) => hit,
            Err(_) if voice == Voice::Note => return found,
            Err(why) => return found.or(Some(format!("{} cannot be judged against the stock beside this setup's own stock ({why})", step(i)))),
        };
        if found.is_some() {
            continue; // the cut still counts for the operations after it
        }
        // Only the touch itself is there to meet material.
        let touch = probe && path.probes.iter().any(|t| Some(t.index) == i);
        let how = match m.kind {
            MoveKind::Rapid => How::Rapid,
            _ if probe => How::Probe,
            _ => How::Cut(plan_top),
        };
        let cut = hit.cut.filter(|_| !touch);
        found = match voice {
            Voice::Hold => said(i, m, cut, hit.body, how),
            Voice::Note => noted(i, m, cut, hit.body, how),
        };
    }
    found
}

/// The lowest point of a tool with `bands` over its tip in one move of a rotary
/// path. A tool on its side has its holder under its tip.
fn lowest(m: &Move, bands: &[HolderBand]) -> f64 {
    let up = m.axis.and_then(crate::cl::normalize_axis).map_or(1.0, |a| a[2]);
    let side = (1.0 - up * up).max(0.0).sqrt();
    let under = |b: &HolderBand| (b.above * up).min((b.above + b.len) * up) - b.r * side;
    m.from.z.min(m.to.z) + bands.iter().map(under).fold(0.0, f64::min)
}

/// Who asks: the clause of the post gate, or the note of [`super::empty_block`].
#[derive(Clone, Copy, PartialEq)]
enum Voice {
    Hold,
    Note,
}

/// The words of the note for one move; `None` for a cut.
fn noted(i: Option<usize>, m: &Move, cut: Option<f64>, body: Option<f64>, how: How) -> Option<String> {
    let low = z(m.from.z.min(m.to.z));
    match (cut, body, how) {
        (_, _, How::Cut(_)) | (None, None, _) => None,
        (Some(_), _, How::Rapid) => Some(format!("{} rapids at {low} into it", step(i))),
        (Some(_), _, How::Probe) => Some(format!("{} takes the probe at {low} into it", step(i))),
        (None, Some(_), _) => Some(format!("the shank or holder meets it in {} at {low}", step(i))),
    }
}

/// What a move may take from the standing stock.
#[derive(Clone, Copy)]
enum How {
    Rapid,
    /// A probe on its way to a touch.
    Probe,
    /// A cut, down from this top.
    Cut(f64),
}

/// The refusal of one move: `cut` and `body` are the tops of the highest
/// column that the cutter, and the shank or holder, meet.
fn said(i: Option<usize>, m: &Move, cut: Option<f64>, body: Option<f64>, how: How) -> Option<String> {
    let low = z(m.from.z.min(m.to.z));
    let stands = |top: f64| format!("stock that the setup before leaves standing to {} beside this setup's own stock", z(top));
    match (cut, body, how) {
        (Some(top), _, How::Rapid) => Some(format!("{} rapids at {low} into {}", step(i), stands(top))),
        (Some(top), _, How::Probe) => Some(format!("{} takes the probe at {low} into {}", step(i), stands(top))),
        (Some(top), _, How::Cut(plan_top)) if top > plan_top + TOL => {
            Some(format!("{} cuts at {low} into {}, above the top that the operation is planned from ({})", step(i), stands(top), z(plan_top)))
        }
        (_, Some(top), _) => Some(format!("the shank or holder meets, in {} at {low}, {}", step(i), stands(top))),
        _ => None,
    }
}

/// A move as the refusals say it: one of the path, or of the link to it.
fn step(i: Option<usize>) -> String {
    i.map_or_else(|| "the link to it".to_owned(), |i| format!("move {i}"))
}

/// A height as the refusals say it.
fn z(v: f64) -> String {
    format!("Z{}", (v * 1000.0).round() / 1000.0)
}

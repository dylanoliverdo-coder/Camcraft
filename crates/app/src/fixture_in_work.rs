//! Workholding that is drawn inside the part or inside the uncut stock of
//! its setup (#9034). Steel and material cannot share a place. A strap
//! that is drawn 7 mm down in the stock lies on top of it on the machine,
//! 7 mm higher than every fixture verdict of the setup read. So the post
//! is held by name, as `fixture_carried` holds it for the stock that a
//! setup takes over.
//!
//! Provenance: our own design, the counterpart of the #321 clause for a
//! setup's own block; the overlap test is `fixture_clash`'s. No vendor
//! material consulted.
//!
//! ## The laws here
//!
//! - **The program that posts.** Only its operations count
//!   (`active_program`): a suppressed one cuts nothing, and a setup with no
//!   other operation is not judged. A probe cuts nothing either.
//! - **The block while it is whole.** The stock holds the post until the
//!   first operation of the hold that can cut. After it, a clamp on a cut
//!   face stands inside the declared block and clear of the real material,
//!   so steel in the block of a later setup of that hold is named as not
//!   judged: never refused, never silent. "Its own stock" that somebody picked
//!   there, or in an empty setup before it, says that another part lies in the
//!   hold (#9854): its block is whole, and steel in it holds the post. A stock that is taken over is
//!   `fixture_carried`'s and `seat_check`'s.
//! - **The part always.** The finished part is material in every setup.
//!   Only a part that shares space with the setup's stock box, or that an
//!   operation of the setup machines, is read: a reference body beside the
//!   job is not in the machine. A model that the
//!   user marked as raw stock only is no part (`stock_source`): a jaw may
//!   stand where an earlier setup cut the casting away.
//! - **Contact is by design** ([`PENETRATION_MM`]), and a known import
//!   error of one of the two bodies is an allowance on top of it, as is the
//!   chord error of a fixture that we draw from a profile. A built-in chuck
//!   gets no allowance: it is read with its round faces clear of the work
//!   and closed on the true bar (`accessory::chuck::open_shells`), because
//!   the flats that we draw are not steel in the work. This holds only while
//!   the drawn mesh is the one of its sizes: a shape that took its place is
//!   read as it is drawn (#9682).
//!   An overlap that only the allowance excuses is named as not judged.
//! - **An open mesh cannot say,** and neither can a surface that is drawn in
//!   the two windings. Where its box overlaps the other box, the gate names
//!   the pair as not judged. It is never read as clear.
//! - **Live, never in a stamp**, as every workholding law.

use flecs_ecs::prelude::{Entity, World};

use crate::accessory::{Accessory, chuck};
use crate::fixture_clash::{PENETRATION_MM, Solid, place};
use crate::geometry::Triangle;
use crate::operation::SrcRef;
use crate::schema::Operation;
use crate::stock::StockShape;
use crate::stock_sim::{carry, route::{picked_on_the_way, route}};
use crate::tools::ToolKind;
use crate::{active_program, fixture, model, model_fidelity, setup, setup_align, setup_stock, stock_source};

/// The phrase that every refusal of this clause carries.
pub const FIXTURE_IN_WORK: &str = "is drawn inside";
/// How each line about the pairs that nobody can judge starts.
pub const NOT_JUDGED: &str = "not checked for steel inside the work";
const OPEN_MESH_WHY: &str = "one of the two is not a closed solid: its mesh has a gap, or a surface that is drawn on both sides; \
                             compare the model with the machine";
const COARSE_WHY: &str = "the two overlap by less than the known error of their facets; compare the model with the machine";
/// Why steel in a block that an earlier setup of the hold cut is not judged.
pub const CUT_STOCK_WHY: &str = "an earlier setup can have cut that stock, and the fixture is not compared with what is left; \
                                 make sure that the fixture stands where the stock is cut away";

/// A body that the steel must stand clear of.
struct Work {
    /// "the part 'x'" or "the stock 'x'".
    what: String,
    tris: Vec<Triangle>,
    /// Its known import error, mm.
    chord: f64,
    /// The stock, not the finished part.
    stock: bool,
    /// A block that the program can have cut before this setup.
    cut: bool,
}

/// The known import error of `e`, mm: zero at full fidelity. An error that
/// nobody knows is no allowance: the body is read as it is drawn.
fn chord(world: &World, e: &Entity) -> f64 {
    model_fidelity::chord_of(world, e).filter(|c| *c < model_fidelity::UNKNOWN_MM).unwrap_or(0.0)
}

/// Does fixture `e` show a mesh that the sizes of `a` do not make? A project
/// that was saved after an import over a built-in chuck keeps the sizes of the
/// chuck beside the shape that took its place (#9682).
fn replaced(world: &World, e: &Entity, a: &Accessory) -> bool {
    model::facets_of(world, e).is_some_and(|drawn| !drawn.is_empty() && !a.is_drawn_as(&drawn))
}

/// The steel of fixture `e` in the frame of its setup. A built-in chuck is
/// read with its round faces clear of the work that it closes on. Where
/// another shape is in the place of the chuck, that shape is the steel.
fn steel_of(world: &World, e: &Entity, bar: Option<f64>) -> Option<Vec<Triangle>> {
    let chuck = fixture::def_of(world, e).and_then(|d| d.accessory).filter(|a| !replaced(world, e, a));
    let open = chuck.and_then(|a| chuck::open_shells(&a, bar));
    match open.zip(model::transform_of(world, e)) {
        Some((tris, at)) => Some(tris.into_iter().map(|t| place(t, at)).collect()),
        None => model::world_facets(world, e).map(|t| t.to_vec()),
    }
}

/// The diameter of the bar that setup `here` stands on, when it is one.
pub(crate) fn bar_of(world: &World, here: Option<&str>) -> Option<f64> {
    match model::stock_def_of(world, &setup_stock::effective_stock_entity(world, here)?)? {
        StockShape::Cylinder { diameter, .. } => Some(diameter),
        _ => None,
    }
}

/// Can `op` take material off the stock? All but a probe can, whatever its
/// path says: a path that is missing or old is no proof that it does not.
fn can_cut(world: &World, op: &Operation) -> bool {
    let tool = model::find_by_name(world, &op.tool).and_then(|t| model::tool_of(world, &t));
    tool.is_none_or(|t| t.kind != ToolKind::Probe)
}

/// One setup of the program that posts.
struct Held {
    setup: Option<String>,
    /// Can one of its operations cut?
    cuts: bool,
    /// The bodies that its operations machine, by name.
    machined: Vec<String>,
}

/// The setups of the program that posts, in order.
fn setups_of(world: &World) -> Vec<Held> {
    let mut out: Vec<Held> = Vec::new();
    for (_, e) in active_program::active(world) {
        let Some(op) = model::operation_of(world, &e) else { continue };
        let (here, cuts) = (setup::effective(world, op.setup.as_deref()), can_cut(world, &op));
        let machined: Vec<String> = match op.src {
            SrcRef::Stock => Vec::new(),
            SrcRef::Entity(name) => vec![name],
            SrcRef::Selection(picks) => picks.into_iter().map(|p| p.entity).collect(),
        };
        match out.last_mut() {
            Some(last) if last.setup == here => {
                last.cuts |= cuts;
                last.machined.extend(machined);
            }
            _ => out.push(Held { setup: here, cuts, machined }),
        }
    }
    out
}

/// Can the stock be cut when the program comes into `to` from `from`, where
/// it was `cut` or not? A clip in the same hold keeps the cuts (#320) and a
/// new block has none. The own stock that somebody picked is another part, also
/// in the same hold (#9854). A body that is carried need not be the block that a
/// later setup declares, so it counts as cut.
fn cut_on_entry(world: &World, from: Option<&str>, to: Option<&str>, mut cut: bool) -> bool {
    let mut frame = from.map(str::to_owned);
    for next in route(world, from, to) {
        cut = match carry::entry(world, frame.as_deref(), next.as_deref()) {
            Ok(carry::Entry::Clip) => cut && next.as_deref().and_then(|name| picked_on_the_way(world, frame.as_deref(), name)).is_none(),
            Ok(carry::Entry::NewBlock) => false,
            Ok(carry::Entry::Carry(_)) | Err(_) => true,
        };
        frame = next;
    }
    cut
}

/// How to say that the block of `here` is the part that an earlier setup cut, where a pick in the same hold
/// says that it is another one.
fn same_part(world: &World, here: Option<&str>) -> Option<String> {
    let (before, other) = picked_on_the_way(world, None, here?)?;
    Some(format!("; if it is the part of '{before}', let '{other}' take what '{before}' leaves behind"))
}

/// The parts that setup `here` holds and its own block, which the program
/// can have `cut` before.
fn work_of(world: &World, cut: bool, held: &Held) -> Vec<Work> {
    let here = held.setup.as_deref();
    let block = setup_stock::effective_stock_aabb(world, here);
    let in_block = |tris: &[Triangle]| {
        block.is_none_or(|b| {
            setup_align::bounds(tris.iter().flat_map(|t| [t.a, t.b, t.c])).is_some_and(|p| {
                p.min.x < b.max.x && b.min.x < p.max.x && p.min.y < b.max.y && b.min.y < p.max.y && p.min.z < b.max.z && b.min.z < p.max.z
            })
        })
    };
    let raw = stock_source::stock_only_model(world);
    let mut out: Vec<Work> = model::model_entities(world)
        .into_iter()
        .filter(|(_, e)| setup_align::is_part(world, e) && stock_source::judged(world, e, raw))
        .filter_map(|(name, e)| {
            let tris = setup_align::facets_in(world, &e, here)?;
            (held.machined.contains(&name) || in_block(&tris)).then(|| Work { what: format!("the part '{name}'"), tris, chord: chord(world, &e), stock: false, cut: false })
        })
        .collect();
    if !setup_stock::uses_carried_stock(world, here)
        && let Some((e, tris)) = setup::stock_entity(world, here).and_then(|e| model::world_facets(world, &e).map(|t| (e, t)))
    {
        let name = setup::stock_entity_name(world, here);
        out.push(Work { what: format!("the stock '{name}'"), tris, chord: chord(world, &e), stock: true, cut });
    }
    out
}

/// What the gate says about steel in the work.
#[derive(Debug, Default)]
pub struct InWork {
    /// One problem for each fixture that stands in the part or in the whole
    /// block of a setup that the program cuts in.
    pub problems: Vec<String>,
    /// The pairs that nobody can judge, in one line.
    pub not_judged: Option<String>,
}

/// The gate's clause.
#[must_use]
pub fn judge(world: &World) -> InWork {
    let mut out = Vec::new();
    let (mut open, mut in_cut, mut coarse) = (Vec::new(), Vec::new(), Vec::new());
    let mut cut = false;
    let mut before: Option<Option<String>> = None;
    for held in setups_of(world) {
        let here = held.setup.clone();
        let was_cut = cut;
        if let Some(from) = &before {
            cut = cut_on_entry(world, from.as_deref(), here.as_deref(), cut);
        }
        let (cut_before, whole_again) = (cut, was_cut && !cut);
        cut |= held.cuts;
        before = Some(here.clone());
        let steel = fixture::tagged(world, here.as_deref());
        if steel.is_empty() {
            continue;
        }
        let work = work_of(world, cut_before, &held);
        let work: Vec<(&Work, Solid)> = work.iter().map(|w| (w, Solid::new(&w.tris))).collect();
        let bar = bar_of(world, here.as_deref());
        for (fname, fe) in steel {
            let Some(tris) = steel_of(world, &fe, bar) else { continue };
            // An imported mesh has the first error, a drawn profile the second.
            let own = chord(world, &fe) + fixture::profile_collision_chord_error(world, &fe);
            let solid = Solid::new(&tris);
            let setup = here.as_deref().map(|s| format!("setup '{s}': ")).unwrap_or_default();
            let mut hits: Vec<(&Work, [f64; 3])> = Vec::new();
            for (w, body) in &work {
                let depth = PENETRATION_MM + w.chord + own;
                let pair = || format!("{setup}fixture '{fname}' against {}", w.what);
                match body.clash(&solid, depth) {
                    Some(_) if w.cut => in_cut.push(pair()),
                    Some(at) => hits.push((w, at)),
                    // The known error excuses no open mesh: nobody can read one.
                    None if body.unread(&solid, PENETRATION_MM) => open.push(pair()),
                    None if depth > PENETRATION_MM && body.clash(&solid, PENETRATION_MM).is_some() => coarse.push(pair()),
                    None => {}
                }
            }
            let Some((_, at)) = hits.first() else { continue };
            let what: Vec<&str> = hits.iter().map(|(w, _)| w.what.as_str()).collect();
            // Another stock does not move the finished part.
            let only_stock = hits.iter().all(|(w, _)| w.stock);
            out.push(format!(
                "{setup}fixture '{fname}' {FIXTURE_IN_WORK} {} (near {:.2}, {:.2}, {:.2}) - on the machine it stands clear of the \
                 material, so the checks read it in the wrong place; move the fixture, or correct its size, the model or the stock{}",
                what.join(" and "),
                at[0],
                at[1],
                at[2],
                same_part(world, here.as_deref()).filter(|_| whole_again && only_stock).unwrap_or_default()
            ));
        }
    }
    let said: Vec<String> = [(open, OPEN_MESH_WHY), (in_cut, CUT_STOCK_WHY), (coarse, COARSE_WHY)]
        .into_iter()
        .filter(|(pairs, _)| !pairs.is_empty())
        .map(|(pairs, why)| format!("{NOT_JUDGED}: {} - {why}", pairs.join(", ")))
        .collect();
    InWork { problems: out, not_judged: (!said.is_empty()).then(|| said.join("; ")) }
}

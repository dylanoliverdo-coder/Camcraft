//! A copied stock that its source outgrew (#8078).
//!
//! `CreateSetup` from a datum copies the stock of the source setup one
//! time. When the user makes the source stock larger later, the copy stays
//! as it was. A setup that starts from its own stock is then planned and
//! judged against less material than the source setup hands on, and a rapid
//! can go into material that no check sees. The document holds the two
//! blocks and the turn between them, so the post gate compares them.
//!
//! ## The laws here
//!
//! - **Only an unedited copy is judged** (`schema::CopiedStock`). A stock
//!   that the user stated for the setup is the user's word: a different
//!   piece, or material removed outside the program (#320).
//! - **A copy of a copy is compared with the first stock** that is not an
//!   unedited copy itself. A setup between needs no operation for that.
//! - **The copy that a setup stands on is judged** (#8830), not only its own
//!   one: a setup that takes what the one before it leaves is planned on the
//!   block of the setup where that carry starts, with or without an operation.
//!   A cut in the source setup, or in a setup between it and the copy, brings
//!   the real block instead when the simulation carries it past the copy: the
//!   copy then holds nothing. A cut before the source setup does not, and no
//!   cut does behind a block that the user set between: the simulation is
//!   clipped to the copy there.
//! - **Only missing material holds the post.** A copy that is larger than
//!   the source stock is the safe side for a path. It is not for the touch of
//!   "Probe work offset" (#8830): a touch that expects the stock above the
//!   source stock sets the offset wrong, so it holds the post too. Above a
//!   stock that the user stated, that touch gets a note with both heights: the
//!   stated stock can be a different piece.
//! - **The blocks are compared, not what the cuts leave.** Material that
//!   the source setup removes does not reduce its block here. The way out is
//!   to state the stock of the setup, or to take what the earlier one leaves.
//!
//! Provenance: our own design; the point-in-box and point-in-cylinder
//! tests are standard geometry. No vendor implementation inspected.

use flecs_ecs::prelude::World;

use crate::commands::setup_probe::find_setup_probe;
use crate::geometry::{Point3, Triangle, quat_rotate_point, transform_point};
use crate::model;
use crate::posting::GateWarning;
use crate::schema::Location;
use crate::setup;
use crate::setup_align;
use crate::setup_stock::{self, StockSource};
use crate::stock::StockShape;
use crate::stock_sim::{Cut, cut_of, route};

/// The least missing length that holds the post, mm: under the output
/// resolution of a post, over the snap of a turned block (1e-6 mm).
const TOL: f64 = 1e-3;

/// The kind of the note of [`warnings`].
pub(crate) const STATED_STOCK: &str = "probe_on_stated_stock";

/// The problem of each setup of the program that stands on an unedited copy
/// of a stock that is larger now, or whose work-offset probe expects such a
/// copy above the stock that it came from. One line for each old copy, and
/// one for each such probe.
#[must_use]
pub fn program_problems(world: &World) -> Vec<String> {
    // Each stock setup compared, and whether its copy holds the post. An excuse
    // is of one setup of the program only, so it is not kept here.
    let mut judged: Vec<(String, bool)> = Vec::new();
    let mut out = Vec::new();
    for (name, cuts) in program_setups(world) {
        let stands = stands_on(world, &name);
        let held = if let Some((_, held)) = judged.iter().find(|(s, _)| *s == stands) {
            *held
        } else if stands != name && cuts.iter().all(|cut| real_block_passes(world, &stands, &name, cut)) {
            false
        } else {
            // A setup that cuts on its own copy is judged always (#8078).
            let why = problem(world, &stands, &name);
            judged.push((stands.clone(), why.is_some()));
            let held = why.is_some();
            out.extend(why);
            held
        };
        if !held {
            out.extend(probe_problem(world, &stands, &name));
        }
    }
    out
}

/// Each setup of the program in its order, with the setups that cut before it in two
/// lists: all of them, and those that cut at their own place (#9101). The rapids and
/// the program simulation go through a member of a folder with copy 1 off, the
/// incoming stock does not, so the real block must come past a copy on both ways.
pub(crate) fn program_setups(world: &World) -> Vec<(String, [Vec<String>; 2])> {
    let mut out: Vec<(String, [Vec<String>; 2])> = Vec::new();
    let mut cuts: [Vec<String>; 2] = Default::default();
    let off = crate::pattern_folder::off_their_place(world, None);
    for (op_name, e) in setup::operation_order(world) {
        let Some(op) = model::operation_of(world, &e).filter(|op| !op.suppressed) else {
            continue;
        };
        let Some(name) = setup::effective(world, op.setup.as_deref()) else {
            continue;
        };
        if out.iter().all(|(seen, _)| *seen != name) {
            out.push((name.clone(), cuts.clone()));
        }
        // The simulation starts at the first operation that it counts as a cut.
        if cut_of(world, &op) != Cut::Counted {
            continue;
        }
        let [all, own_place] = &mut cuts;
        if !off.contains(&op_name) && !own_place.contains(&name) {
            own_place.push(name.clone());
        }
        if !all.contains(&name) {
            all.push(name);
        }
    }
    out
}

/// Whether the simulation brings the real block into `user` past the copy of
/// `stands`. Two things are necessary:
///
/// - The last cut before the copy (`cut`: the setups that cut) is in the source
///   setup of the copy, or in a setup after it. A cut before the source setup
///   is on the block that stood there before the user set the source stock.
/// - The simulation carries that stock into `user` in one step. Behind a block
///   that the user set between them, it is clipped to the copy too.
///
/// After a cut between the copy and `user`, the simulation comes from that
/// setup. The caller asks for each setup in the order of the program and stops
/// at the first one that is not excused, so the real block is in that setup.
fn real_block_passes(world: &World, stands: &str, user: &str, cut: &[String]) -> bool {
    let between = same_block_before(world, user).into_iter().take_while(|s| s != stands).find(|s| cut.contains(s));
    if let Some(last) = between {
        return route::carries_past(world, &last, user);
    }
    let before = same_block_before(world, stands);
    let source = source_setup(world, stands).and_then(|from| before.iter().position(|s| *s == from));
    let last = source.and_then(|at| before.iter().take(at + 1).find(|s| cut.contains(s)));
    last.is_some_and(|last| route::carries_past(world, last, user))
}

/// The setups before `name` that hold the same block, the nearest one first. A
/// setup with its own stock in a different hold takes a new block (#320), so
/// what stands before it is a different piece.
pub(crate) fn same_block_before(world: &World, name: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut at = name.to_owned();
    while let Some(before) = setup_stock::previous(world, &at) {
        if setup_stock::effective(world, &at) == Some(StockSource::Own) && !setup_stock::same_hold(world, &before, &at) {
            break;
        }
        out.push(before.clone());
        at = before;
    }
    out
}

/// The setup whose block `name` stands on: `name`, or the setup where its
/// carry starts. A carry that the simulation refuses is walked too, so an old
/// copy behind it is still named.
pub(crate) fn stands_on(world: &World, name: &str) -> String {
    let mut at = name.to_owned();
    // Each step goes one setup back, so the count of setups is the limit.
    for _ in 0..setup::names(world).len() {
        if setup_stock::effective(world, &at) != Some(StockSource::FromPrevious) {
            break;
        }
        let Some(before) = setup_stock::previous(world, &at) else { break };
        at = before;
    }
    at
}

/// Whether `name` starts from its own stock, still the unedited copy.
pub(crate) fn is_copy(world: &World, name: &str) -> bool {
    setup_stock::effective(world, name) == Some(StockSource::Own) && !setup_stock::has_declared_stock(world, Some(name))
}

/// Why the touch of the work-offset probe of `user` expects an old block above
/// the stock that the program has there, if it does. The old block is the
/// unedited copy that `user` stands on (`stands`). The generated path is read,
/// so a probe that aims at what the earlier cuts leave passes. A new block in a
/// different hold is not the piece of the source stock. The own old block of a
/// setup that takes an earlier stock is not read by the probe (#8770).
fn probe_problem(world: &World, stands: &str, user: &str) -> Option<String> {
    let (probe, touch) = touch_of(world, user)?;
    if !is_copy(world, stands) {
        return None;
    }
    let from = source_setup(world, stands).filter(|from| same_block_before(world, stands).contains(from))?;
    let what = lower_there(world, &from, user, touch)?;
    Some(format!(
        "{probe}: 'Probe work offset' of setup '{user}' expects the top of the stock of setup '{stands}', a copy of \
         the stock of setup '{from}', but {what} - the probe sets a wrong work offset or finds nothing: set the \
         stock of '{stands}' again, or let it take what the setup before it leaves behind"
    ))
}

/// How the block of `real` is lower than the touch, at the X and Y of the
/// touch; `None` where it is not.
fn lower_there(world: &World, real: &str, user: &str, touch: Point3) -> Option<String> {
    match top_at(world, real, user, touch) {
        Err(why) => Some(format!("the two stocks cannot be compared ({why})")),
        Ok(Some(top)) if touch.z <= top + TOL => None,
        Ok(Some(top)) => Some(format!("that stock is {} lower there now", length(touch.z - top))),
        Ok(None) => Some("that stock has no material there now".to_owned()),
    }
}

/// The work-offset probe of `user` and the point where its path expects the
/// stock. `None` for a suppressed probe, and without a path: such a program
/// does not post, the freshness law holds it.
pub(crate) fn touch_of(world: &World, user: &str) -> Option<(String, Point3)> {
    let probe = find_setup_probe(world, user)?;
    let e = model::find_by_name(world, &probe)?;
    if model::operation_of(world, &e)?.suppressed {
        return None;
    }
    let touch = model::with_toolpath(world, &e, |t| {
        t.path.probes.first().and_then(|p| t.path.moves.get(p.index)).map(|m| m.to)
    })??;
    Some((probe, touch))
}

/// The work-offset probes that expect a stock that the user stated, where the
/// stock that its setup was made from is lower in the same hold (#8830). The
/// two can be different pieces, so this is a note and holds nothing.
pub(crate) fn warnings(world: &World) -> Vec<GateWarning> {
    program_setups(world).into_iter().filter_map(|(user, _)| stated_note(world, &user)).collect()
}

/// [`warnings`] as lines, of the operations `ops` or of all.
#[must_use]
pub fn texts(world: &World, ops: Option<&[String]>) -> Vec<String> {
    let of = |w: &GateWarning| ops.is_none_or(|o| o.contains(&w.op));
    warnings(world).into_iter().filter(of).map(|w| format!("{}: {}", w.op, w.message)).collect()
}

fn stated_note(world: &World, user: &str) -> Option<GateWarning> {
    let (probe, touch) = touch_of(world, user)?;
    let stands = stands_on(world, user);
    let stated = if is_copy(world, &stands) { source_setup(world, &stands)? } else { stands };
    let from = source_setup(world, &stated).filter(|from| same_block_before(world, &stated).contains(from))?;
    let top = top_at(world, &from, user, touch).ok()?;
    if top.is_some_and(|top| touch.z <= top + TOL) {
        return None;
    }
    let there = top.map_or_else(|| "has no material there".to_owned(), |top| format!("ends at Z {} there", length(top)));
    let message = format!(
        "'Probe work offset' of setup '{user}' expects the stock that you set in setup '{stated}' at Z {}, but the \
         stock of setup '{from}' {there} - if the two are the same piece, the probe sets a wrong work offset: set the \
         stock of '{stated}' again",
        length(touch.z)
    );
    Some(GateWarning { op: probe, kind: STATED_STOCK, message })
}

/// The highest Z of the block of setup `of` over the X and Y of `p`, in the
/// frame of setup `seen`; `None` where the block has no material.
fn top_at(world: &World, of: &str, seen: &str, p: Point3) -> Result<Option<f64>, String> {
    let t = crate::setup_relative::transform_between(world, of, seen)?;
    let facets = setup::stock_entity(world, Some(of))
        .and_then(|e| model::world_facets(world, &e))
        .ok_or_else(|| format!("the stock of '{of}' has no geometry"))?;
    let turn = |q: Point3| transform_point(q, t.pos, t.rot);
    let facets: Vec<Triangle> = facets.iter().map(|f| Triangle::new(turn(f.a), turn(f.b), turn(f.c))).collect();
    let above = facets.iter().flat_map(|f| [f.a.z, f.b.z, f.c.z]).fold(f64::NEG_INFINITY, f64::max) + 1.0;
    if !(above.is_finite() && p.is_finite()) {
        return Err("a point of a stock is not a finite number".into());
    }
    Ok(crate::pick::soup_hit(&facets, [p.x, p.y, above], [0.0, 0.0, -1.0]).map(|(_, hit)| hit[2]))
}

/// Whether a pick of the own stock in `name` gives an old copy, which holds the post (#9854).
pub(crate) fn pick_is_old(world: &World, name: &str) -> bool {
    !setup_stock::has_declared_stock(world, Some(name)) && old(world, name, name).is_some()
}

fn problem(world: &World, name: &str, user: &str) -> Option<String> {
    is_copy(world, name).then(|| old(world, name, user))?
}

/// Why the own stock of `name` is a copy that is too small now, if it is.
/// `user` is the setup of the program that stands on it.
fn old(world: &World, name: &str, user: &str) -> Option<String> {
    let from = source_setup(world, name)?;
    let own = setup::stock_entity(world, Some(name))?;
    let shape = model::stock_def_of(world, &own)?;
    let at = model::transform_of(world, &own).unwrap_or_default();
    let source = model::world_facets(world, &setup::stock_entity(world, Some(&from))?)?;
    let missing = crate::setup_relative::transform_between(world, &from, name).and_then(|t| {
        let points: Vec<Point3> =
            source.iter().flat_map(|f| [f.a, f.b, f.c]).map(|p| transform_point(p, t.pos, t.rot)).collect();
        let copy = setup_align::bounds(model::world_facets(world, &own).unwrap_or_default().iter().flat_map(|f| [f.a, f.b, f.c]));
        missing(&points, &shape, at, copy.map(|b| (b.min, b.max)))
    });
    let what = match missing {
        Ok(m) if m.is_empty() => return None,
        Ok(m) => format!("the stock of '{from}' is larger now and stands past it by {}, seen in '{name}'",m.join(", ")),
        Err(why) => format!("the two stocks cannot be compared ({why})"),
    };
    let stands = if user == name { String::new() } else { format!("setup '{user}' takes the stock of '{name}', and ") };
    Some(format!(
        "setup '{name}' starts from its own stock, a copy of the stock of setup '{from}', but {what} - \
         {stands}a rapid in '{user}' can go into material that no check sees: set the stock of '{name}' again, \
         or let it take what the setup before it leaves behind"
    ))
}

/// The setup whose stock the copy of `name` goes back to: the first one that
/// is not an unedited copy itself. A setup between that takes what the one
/// before it leaves stands on the stock that it carries.
fn source_setup(world: &World, name: &str) -> Option<String> {
    let datum = |s: &str| setup::def_of(world, s).map(|d| d.datum_from).filter(|d| !d.is_empty() && setup::exists(world, d));
    let mut from = datum(name)?;
    // Each step goes to an earlier copy, so the count of setups ends a ring.
    for _ in 0..setup::names(world).len() {
        from = setup_stock::effective_stock_setup(world, Some(&from)).unwrap_or(from);
        if setup_stock::has_declared_stock(world, Some(&from)) {
            break;
        }
        let Some(before) = datum(&from) else { break };
        from = before;
    }
    (from != name).then_some(from)
}

/// Where `points` stand outside the copy, each as a length and a side.
/// A box and a bar are read in their own frame; a copy of a model is read
/// by its bounds (`copy`).
pub(crate) fn missing(points: &[Point3], shape: &StockShape, at: Location, copy: Option<(Point3, Point3)>) -> Result<Vec<String>, String> {
    let undo = setup_align::inverse(at);
    let (lo, hi, rot, round) = match shape {
        StockShape::Box { dx, dy, dz } => {
            (Point3::new(-dx * 0.5, -dy * 0.5, 0.0), Point3::new(dx * 0.5, dy * 0.5, *dz), Some(at.rot), None)
        }
        StockShape::Cylinder { diameter, height } => {
            (Point3::ZERO, Point3::new(0.0, 0.0, *height), Some(at.rot), Some(diameter * 0.5))
        }
        StockShape::FromModel { .. } => {
            let (lo, hi) = copy.ok_or("the copy has no geometry")?;
            (lo, hi, None, None)
        }
    };
    let mut past = [0.0_f64; 6];
    let mut out_of_round = 0.0_f64;
    for p in points {
        let q = if rot.is_some() { transform_point(*p, undo.pos, undo.rot) } else { *p };
        if !q.is_finite() {
            return Err("a point of a stock is not a finite number".into());
        }
        let sides = [lo.x - q.x, q.x - hi.x, lo.y - q.y, q.y - hi.y, lo.z - q.z, q.z - hi.z];
        for (i, v) in sides.into_iter().enumerate() {
            // The side of a bar is its radius, not a flat face.
            if round.is_none() || i >= 4 {
                past[i] = past[i].max(v);
            }
        }
        if let Some(r) = round {
            out_of_round = out_of_round.max(q.x.hypot(q.y) - r);
        }
    }
    let mut out: Vec<String> = past
        .into_iter()
        .enumerate()
        .filter(|(_, v)| *v > TOL)
        .map(|(i, v)| format!("{} {}", length(v), side(i, rot)))
        .collect();
    if out_of_round > TOL {
        out.push(format!("{} out from its round side", length(out_of_round)));
    }
    Ok(out)
}

pub(crate) fn length(v: f64) -> String {
    let v = (v * 1e3).round() / 1e3;
    format!("{v} mm")
}

/// The words for side `i` (-X, +X, -Y, +Y, -Z, +Z of the block) in the
/// setup frame; a side that is not square to the frame says so.
fn side(i: usize, rot: Option<[f64; 4]>) -> String {
    const NAMES: [&str; 6] = ["-X", "+X", "-Y", "+Y", "-Z", "+Z"];
    let sign = if i.is_multiple_of(2) { -1.0 } else { 1.0 };
    let mut n = [0.0; 3];
    n[i / 2] = sign;
    let n = Point3::new(n[0], n[1], n[2]);
    let n = rot.map_or(n, |r| quat_rotate_point(r, n));
    let square = [-n.x, n.x, -n.y, n.y, -n.z, n.z].into_iter().position(|v| v > 1.0 - 1e-9);
    match square {
        Some(k) => format!("in {}", NAMES[k]),
        None => format!("in {} of the tilted block", NAMES[i]),
    }
}

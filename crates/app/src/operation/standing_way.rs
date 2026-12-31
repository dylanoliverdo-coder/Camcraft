//! What [`super::standing_path`] judges against (#9175): the block that a setup
//! is planned on, and the stock that comes into the setup where the program sim
//! refuses to say it.
//!
//! ## The laws here
//!
//! - **The block is the one that the setup stands on.** A setup that takes what
//!   the one before it leaves does not read its own block: its block is the one
//!   of the setup where that stock begins, turned into this hold. The stock can
//!   go past a setup in one carry (#8830), and then past the block of it too.
//! - **What cannot be cut stands.** A tilted or rotary operation, and a clip that
//!   the sim refuses, leave their material: more stock, never less.
//! - **A cut is where the post writes it.** A member of a pattern folder is cut at
//!   each copy that is on, and not at copy 1 when that is off (#9249).
//! - **Each setup on the way counts**, also one with no operation that can be
//!   read. A new block ends all that was before it.
//! - **A setup that the program enters has its block**, also when it only probes
//!   there (#9220). The program sim starts at the first cut, so it does not read
//!   that block.
//!
//! Provenance: our own design (`docs/decisions/9175-standing-stock-path.md`,
//! `docs/decisions/9220-probed-block-standing.md`); no vendor material consulted.

use flecs_ecs::prelude::{Entity, World};

use crate::cl::Toolpath;
use crate::cl::transform::translate;
use crate::geo2d::Point2;
use crate::geometry::{Aabb, Mesh, Point3, Triangle, transform_point};
use crate::model;
use crate::posting::pattern::placed_sections;
use crate::schema::Location;
use crate::setup_stock;
use crate::stock::StockShape;
use crate::stock_sim::carry::{Entry, Held, clip_to_setup_stock, entry, first_held_for_carry, one_machine};
use crate::stock_sim::route::carries_past;
use crate::stock_sim::{Cut, Dexel, OwnBlock, Planned, SimOp, cut_of, first_posed, plan_ops, stock_grid};

/// The block that `setup` is planned on, seen from above, and the height over
/// which stock on it is stock of an earlier setup. `standing` is the stock that
/// it is read beside, and `before` the operations that it comes from.
pub(super) fn own_block(world: &World, before: &[(String, Entity)], setup: Option<&str>, standing: &Dexel, radius: f64) -> Result<(OwnBlock, f64), String> {
    if setup_stock::uses_carried_stock(world, setup) {
        return carried_block(world, before, setup, standing.cell);
    }
    let (shape, at) = placed(world, setup)?;
    let axis = transform_point(Point3::new(0.0, 0.0, 1.0), Point3::ZERO, at.rot);
    let (x, y) = (at.pos.x, at.pos.y);
    let block = match shape {
        StockShape::Box { dx, dy, .. } => {
            OwnBlock::Box { lo: Point2::new(x - dx * 0.5, y - dy * 0.5), hi: Point2::new(x + dx * 0.5, y + dy * 0.5) }
        }
        StockShape::Cylinder { diameter, .. } if axis.z.abs() > 0.5 => OwnBlock::Round { center: Point2::new(x, y), radius: diameter * 0.5 },
        _ => OwnBlock::Grid { grid: stock_grid(world, setup, radius)?, slack: 0.0 },
    };
    // The clip left nothing over it.
    Ok((block, f64::INFINITY))
}

fn placed(world: &World, setup: Option<&str>) -> Result<(StockShape, Location), String> {
    let e = crate::setup::stock_entity(world, setup).ok_or("the setup has no stock")?;
    let shape = model::stock_def_of(world, &e).ok_or("the stock lost its shape")?;
    crate::stock_follow::sim_frame(&shape, model::transform_of(world, &e).unwrap_or_default())
}

/// The setup whose block the stock of `setup` begins on.
fn origin_of(world: &World, before: &[(String, Entity)], setup: &str) -> Option<String> {
    let mut to = setup.to_owned();
    for (_, e) in before.iter().rev() {
        let Some(from) = crate::program_entry::effective_setup(world, e).filter(|from| *from != to) else { continue };
        if !carries_past(world, &from, &to) {
            break;
        }
        to = from;
        if !setup_stock::uses_carried_stock(world, Some(&to)) {
            return Some(to);
        }
    }
    setup_stock::carried_origin_stock(world, Some(&to)).map(|(origin, _, _)| origin)
}

/// The block that the stock of `setup` begins on, in the hold of `setup`.
fn carried_block(world: &World, before: &[(String, Entity)], setup: Option<&str>, cell: f64) -> Result<(OwnBlock, f64), String> {
    let to = crate::setup::effective(world, setup).ok_or("no setup")?;
    let origin = origin_of(world, before, &to).ok_or("the block that its stock begins on cannot be read")?;
    let t = crate::setup_relative::transform_between(world, &origin, &to)?;
    // A body that was read again along a new axis is up to a cell and a half
    // larger on each side (`side_on_note`). That is no stock beside the block.
    let slack = if read_again(world, &origin, &to) { 2.0 * cell } else { 0.0 };
    let (shape, at) = placed(world, Some(&origin))?;
    let turned = |p: Point3| transform_point(p, t.pos, t.rot);
    let e = crate::setup::stock_entity(world, Some(&origin)).ok_or("the setup has no stock")?;
    let mut facets = model::world_facets(world, &e).ok_or("the block that its stock begins on has no surface")?;
    facets.iter_mut().for_each(|f| *f = Triangle::new(turned(f.a), turned(f.b), turned(f.c)));
    let b = Mesh::from_facets(facets.clone()).bounds().ok_or("the block that its stock begins on has no surface")?;
    let block = match shape {
        StockShape::Box { .. } if facets.iter().flat_map(|f| [f.a, f.b, f.c]).all(|p| at_a_corner(p, &b)) => {
            OwnBlock::Box { lo: Point2::new(b.min.x - slack, b.min.y - slack), hi: Point2::new(b.max.x + slack, b.max.y + slack) }
        }
        StockShape::Cylinder { diameter, .. } if upright(turned(at.pos), turned(up_from(&at))) => {
            let c = turned(at.pos);
            OwnBlock::Round { center: Point2::new(c.x, c.y), radius: diameter * 0.5 + slack }
        }
        // The facets of a round are inside it, and a column is read by its centre.
        _ => OwnBlock::Grid { grid: Dexel::from_facets(&facets, cell).map_err(|e| e.to_string())?, slack: slack + cell },
    };
    Ok((block, b.max.z + slack))
}

fn up_from(at: &Location) -> Point3 {
    transform_point(Point3::new(0.0, 0.0, 1.0), at.pos, at.rot)
}

fn upright(a: Point3, b: Point3) -> bool {
    (a.x - b.x).hypot(a.y - b.y) < 1e-6
}

/// Whether `p` is at a corner of the box seen from above.
fn at_a_corner(p: Point3, b: &Aabb) -> bool {
    let end = |v: f64, lo: f64, hi: f64| (v - lo).abs().min((v - hi).abs()) < 1e-6;
    end(p.x, b.min.x, b.max.x) && end(p.y, b.min.y, b.max.y)
}

/// Whether a carry between `origin` and `to` reads the stock again, in one step
/// or from setup to setup.
fn read_again(world: &World, origin: &str, to: &str) -> bool {
    let again = |from: &str, to: &str| matches!(entry(world, Some(from), Some(to)), Ok(Entry::Carry(turn)) if turn.re_read());
    let names = crate::setup::names(world);
    let at = |name: &str| names.iter().position(|n| n == name);
    let way = at(origin).zip(at(to)).and_then(|(a, b)| names.get(a..=b)).unwrap_or_default();
    again(origin, to) || way.windows(2).any(|w| again(&w[0], &w[1]))
}

/// The stock on its way through the setups.
struct Way<'a> {
    world: &'a World,
    names: &'a [String],
    radius: f64,
    at: usize,
    /// The setup of the block that the stock is made of.
    origin: usize,
    /// An error counts only while no new block follows it.
    held: Result<Held, String>,
    /// A turning operation cut this block. The columns do not hold that cut.
    turned: bool,
    /// Stock can stand outside the block of a setup.
    clipped: bool,
}

impl<'a> Way<'a> {
    fn new(world: &'a World, names: &'a [String], radius: f64, at: usize) -> Self {
        let held = first_held_for_carry(world, names.get(at).map(String::as_str), radius);
        Self { world, names, radius, at, origin: at, held, turned: false, clipped: false }
    }

    /// Through each setup up to `to`. The clip to the block of `last` is not made:
    /// it takes nothing away outside that block.
    fn go(&mut self, to: usize, last: usize) {
        let first = if to > self.at { self.at + 1 } else { to };
        if to == self.at {
            return;
        }
        for i in first..=to {
            let (from, into) = (&self.names[self.at], &self.names[i]);
            match entry(self.world, Some(from), Some(into)) {
                Ok(Entry::Clip) if one_machine(self.world, from, into).is_ok() => {
                    self.clipped = true;
                    // A block that nobody set is a copy, and can be an old one.
                    if i != last && setup_stock::has_declared_stock(self.world, Some(into)) && let Ok(held) = &mut self.held {
                        // Refused, it takes nothing away.
                        let _ = clip_to_setup_stock(held, self.world, Some(into), self.radius);
                    }
                }
                Ok(Entry::Carry(turn)) => {
                    let (world, origin) = (self.world, self.names[self.origin].as_str());
                    let held = std::mem::replace(&mut self.held, Err(String::new()));
                    self.held = held.and_then(|h| h.into_carried(world, Some(origin))?.carry_read(&turn, crate::stock_sim::TiltRead::Covering)).map(Held::Carried);
                }
                // On a different machine the setup starts on its own block (#404).
                Ok(Entry::NewBlock | Entry::Clip) => *self = Way::new(self.world, self.names, self.radius, i),
                Err(why) => self.held = Err(why),
            }
            self.at = i;
        }
    }

    /// The cut of `p` at the place `shift` from its own one.
    fn cut(&mut self, p: &Planned, shift: [f64; 3]) {
        self.turned |= p.lathe.is_some();
        if p.lathe.is_some() || p.electrode.is_some() || p.rotary.is_some() || first_posed(&p.moves).is_some() {
            return;
        }
        let moved = (shift != [0.0; 3]).then(|| translate(&Toolpath { moves: p.moves.clone(), ..Default::default() }, shift));
        let moves = match &moved {
            None => &p.moves,
            Some(Ok(path)) => &path.moves,
            // What cannot be placed leaves its material.
            Some(Err(_)) => return,
        };
        let ops = [SimOp { moves, radius: p.radius, ball: p.ball, cone: p.cone, corner: p.corner }];
        if let Ok(held) = &mut self.held
            && let Err(why) = if p.drill { held.simulate_drill(&ops) } else { held.simulate(&ops) }
        {
            self.held = Err(why);
        }
    }
}

/// The stock before `setup`, for a clip or a cut that the program sim refuses.
/// `None` where no stock can stand outside the block of `setup`, or where
/// turning made it.
fn uncut_where_unread(world: &World, before: &[(String, Entity)], setup: Option<&str>) -> Result<Option<Dexel>, String> {
    walk(world, before, setup, 0)
}

/// The stocks that a path of `setup` is judged against, each by itself: the
/// blocks that the program enters before its first cut (#9220), then the stock of
/// the program sim before `first`. None of them stands in for another one: a
/// later block can be larger than the one before it.
///
/// # Errors
/// Stock that stands and cannot be read.
pub(super) fn stocks(world: &World, first: &str, before: &[(String, Entity)], setup: Option<&str>) -> Result<Vec<Dexel>, String> {
    let mut out = Vec::new();
    let sim = crate::rest::standing_stock(world, first, setup, f64::INFINITY, crate::stock_sim::TiltRead::Covering);
    for start in entered_uncut(world, before, setup, sim.is_err()) {
        out.extend(walk(world, before, setup, start)?);
    }
    out.extend(match sim {
        Ok(grid) => grid,
        // The sim refuses the clip (a block from a model) or a cut before it.
        // What it cannot cut stands: more stock, never less.
        Err(why) => uncut_where_unread(world, before, setup).map_err(|also| format!("{why}; {also}"))?,
    });
    Ok(out)
}

/// The places of the setups that the program enters, on the block that `setup`
/// is in, before the first setup with a cut that the simulation counts. The
/// simulation starts at that cut, so it does not have their blocks. With
/// `refused` there is no simulation: no cut is its start, and each block that the
/// program enters is read (#9266, a pattern folder over a cap).
fn entered_uncut(world: &World, before: &[(String, Entity)], setup: Option<&str>, refused: bool) -> Vec<usize> {
    let names = crate::setup::names(world);
    let index = |name: Option<String>| names.iter().position(|n| Some(n) == name.as_ref());
    let Some(last) = index(setup.map(str::to_owned)) else { return Vec::new() };
    let new_block = |i: &usize| {
        let (from, into) = (&names[i - 1], &names[*i]);
        match entry(world, Some(from), Some(into)) {
            Ok(Entry::NewBlock) => true,
            Ok(Entry::Clip) => one_machine(world, from, into).is_err(),
            _ => false,
        }
    };
    let fresh = (1..=last).rev().find(new_block).unwrap_or(0);
    // What a wire, a torch or a jet leaves is not judged.
    let judged = |e: &Entity| model::operation_of(world, e).is_some_and(|op| cut_of(world, &op) != Cut::NotCounted);
    let entered: Vec<_> = before
        .iter()
        .filter(|(_, e)| judged(e))
        .filter_map(|op| Some((index(crate::program_entry::effective_setup(world, &op.1))?, op)))
        .filter(|(at, _)| *at >= fresh)
        .collect();
    // An undercut has no moves in the plan: it takes no column down. A pattern
    // folder with an active copy still cuts at that copy's place (#9266).
    let cuts = |op: &(String, Entity)| {
        let folder_skips = crate::stock_sim::active_folder_of(world, &op.0).is_some_and(|(_, def)| {
            crate::pattern_folder::member_problem(world, &op.0, &op.1).is_some()
                || crate::pattern_folder::enabled_offsets(&def).is_empty()
        });
        !refused
            && !folder_skips
            && plan_ops(world, std::slice::from_ref(op)).is_ok_and(|planned| planned.iter().any(|p| !p.moves.is_empty()))
    };
    let first_cut = entered.iter().find(|(_, op)| cuts(op)).map_or(last, |(at, _)| *at);
    let mut out: Vec<usize> = Vec::new();
    for (at, _) in entered.iter().take_while(|(at, _)| *at < first_cut) {
        // A setup that takes what the one before it leaves stands on that block.
        let origin = index(setup_stock::effective_stock_setup(world, Some(&names[*at])));
        let start = origin.map_or(*at, |origin| origin.clamp(fresh, *at));
        // A block that nobody set is a copy, and can be an old one.
        if !out.contains(&start) && (out.is_empty() || setup_stock::has_declared_stock(world, Some(&names[start]))) {
            out.push(start);
        }
    }
    out
}

/// The stock before `setup`, from the block of the setup at `start`.
pub(super) fn walk(world: &World, before: &[(String, Entity)], setup: Option<&str>, start: usize) -> Result<Option<Dexel>, String> {
    let names = crate::setup::names(world);
    let index = |name: Option<&str>| names.iter().position(|n| Some(n.as_str()) == name);
    let Some(last) = index(setup) else { return Ok(None) };
    let mut cuts = Vec::new();
    let mut copies_by_name = std::collections::HashMap::<String, usize>::new();
    let mut folder_moves: usize = 0;
    for (name, e, shifts) in placed_sections(world, before) {
        let at = index(crate::program_entry::effective_setup(world, &e).as_deref()).ok_or("an operation has no setup")?;
        if at < start {
            continue;
        }
        // #9266: keep unsafe or over-cap pattern expansions uncut (safe side).
        if let Some((_, def)) = crate::stock_sim::active_folder_of(world, &name)
            && (crate::pattern_folder::member_problem(world, &name, &e).is_some()
                || crate::pattern_folder::enabled_offsets(&def).is_empty())
        {
            continue;
        }
        let count = copies_by_name.entry(name.clone()).or_insert(0);
        *count += shifts.len();
        if *count > crate::stock_sim::MOST_PLACED_COPIES {
            continue;
        }
        // An operation with no plan leaves its material.
        let planned = plan_ops(world, &[(name, e)]).unwrap_or_default();
        let is_folder = shifts.len() > 1 || shifts.iter().any(|s| *s != [0.0; 3]);
        if is_folder {
            let moves_per_copy: usize = planned.iter().map(|p| p.moves.len()).sum();
            let add = moves_per_copy.saturating_mul(shifts.len());
            if folder_moves.saturating_add(add) > crate::stock_sim::MOST_PLACED_MOVES {
                continue;
            }
            folder_moves += add;
        }
        cuts.push((at, planned, shifts));
    }
    let radius = cuts.iter().flat_map(|(_, planned, _)| planned).map(|p| p.radius).fold(f64::INFINITY, f64::min);
    let mut way = Way::new(world, &names, radius, start);
    for (at, planned, shifts) in &cuts {
        way.go(*at, last);
        for shift in shifts {
            planned.iter().for_each(|p| way.cut(p, *shift));
        }
    }
    way.go(last, last);
    if way.turned || !way.clipped {
        return Ok(None);
    }
    way.held?.into_tops().map(Some)
}

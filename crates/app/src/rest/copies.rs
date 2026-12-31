//! What stands at each copy of an operation in a pattern folder (#9212).
//!
//! The path of an operation is planned one time, at its own place, and the post writes it at each enabled copy of its folder. So
//! the drilled holes and the lowered stock that the plan reads must stand at each of those copies, not at the first one only.
//!
//! - An operation ahead that cuts each copy in the same way counts as it always did: one in the same folder, or one that has a
//!   copy of its own at each place.
//! - For each other one the stock is read at each copy, in the frame of the plan: its path is moved to where it cuts as that copy
//!   sees it. The highest stock of all copies counts. A drilled hole counts when each copy has it, as wide and as deep.
//! - Where a copy meets nothing of them, or the work is too much to read, they count as not there. The first place always counts
//!   (`rest::alone`).
//!
//! The raw stock of a copy is the raw stock of the first one. On one plate (a shift inside the stock) nothing stands past the
//! edge of the plate but the block of another copy (`rest::plate`).
//!
//! Provenance: our own document model of the pattern folders (#3012).

use std::collections::{HashMap, HashSet};
use std::hash::Hasher;

use flecs_ecs::prelude::World;

use super::ahead::Ahead;
use super::stock_state::load_moves;
use super::across::{Chain, Segment, carried_block, chain_of};
use super::one_part::{OnePart, write_step};
use super::{BehindClip, others::{cut_ahead, shown_outside, shows}};
use super::plate::{Plate, Rounding, in_one_block};
use crate::cl::{Toolpath, transform::translate};
use crate::geometry::Point3;
use crate::pattern_folder::{enabled_offsets, folders, offsets};
use crate::stock_sim::{self, CarryTurn};

pub(crate) type V = [f64; 3];

/// Two places nearer than this (mm) are one place.
const SAME: f64 = 1e-6;
/// A moved path is rounded to the micron: its tool is this much wider (mm), so that a cut that is the same covers the same cells.
pub(super) const ROUNDING: f64 = 2e-6;
/// The most copies, and the most moves of all copies together, that are read one by one.
pub(super) const MOST_COPIES: usize = 256;
pub(super) const MOST_MOVES: usize = 1_000_000;

pub(super) fn sub(a: V, b: V) -> V {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

pub(super) fn near(a: V, b: V) -> bool {
    sub(a, b).iter().all(|d| d.abs() < SAME)
}

/// Where the program cuts one operation and the ones ahead of it.
pub(super) struct Placing {
    pub(super) folder: String,
    /// The first place, and the other enabled copies: number and shift. The first place is read also when copy 1 is off: so a
    /// folder can refuse more than the path at its own place, and never less.
    pub(super) own: Vec<(u32, V)>,
    /// Copy 1 is off.
    pub(super) first_off: bool,
    /// The members of the same folder.
    same: HashSet<String>,
    /// The members of the other folders with the shifts of their copies.
    others: HashMap<String, Vec<V>>,
    /// What the pitches of all the folders can lose.
    pub(super) rounding: Rounding,
}

impl Placing {
    /// None for an operation that is cut at its own place only, and while the door is closed (`rest::alone`).
    pub(super) fn of(world: &World, name: &str) -> Option<Self> {
        Some(Self::of_each(world, name)).filter(|p| !p.own.iter().all(|(_, o)| near(*o, [0.0; 3])))
    }

    /// For each operation; one that is in no folder has one copy, at its own place. While the door is closed there is no folder.
    pub(super) fn of_each(world: &World, name: &str) -> Self {
        let mut active = if super::alone::closed() { Vec::new() } else { folders(world) };
        active.retain(|(_, def)| !def.suppressed);
        let rounding = Rounding::of(active.iter().filter(|(_, def)| !def.members.is_empty()).map(|(_, def)| &def.kind));
        let at = active.iter().position(|(_, def)| def.members.iter().any(|m| m == name));
        let (folder, mut own, same) = at.map(|at| active.swap_remove(at)).map_or_else(
            || (String::new(), vec![(1, [0.0; 3])], Vec::new()),
            |(folder, def)| (folder, enabled_offsets(&def), def.members),
        );
        let first_off = !own.iter().any(|(_, o)| near(*o, [0.0; 3]));
        if first_off { own.insert(0, (1, [0.0; 3])) }
        let shifts = |def| enabled_offsets(def).into_iter().map(|(_, o)| o).collect::<Vec<_>>();
        let others = active.iter().flat_map(|(_, def)| def.members.iter().map(|m| (m.clone(), shifts(def)))).collect();
        Self { folder, own, first_off, same: same.into_iter().collect(), others, rounding }
    }

    /// No other folder has a member.
    pub(super) fn no_others(&self) -> bool {
        self.others.is_empty()
    }

    /// The places of `name` in another folder; none for an operation in no folder and for one of this folder.
    pub(super) fn places_in_others(&self, name: &str) -> &[V] {
        self.others.get(name).map_or(&[], Vec::as_slice)
    }

    pub(super) fn places(&self, a: &Ahead) -> Vec<V> {
        self.others.get(&a.name).cloned().unwrap_or_else(|| vec![[0.0; 3]])
    }

    /// The number of the first copy that `a` does not cut as it cuts the first one; `turns` lead from its setup to the one of
    /// the operation.
    pub(super) fn lacks(&self, a: &Ahead, turns: &[CarryTurn]) -> Option<u32> {
        self.lacking(a, turns).next()
    }

    /// The number of each such copy.
    pub(super) fn lacking(&self, a: &Ahead, turns: &[CarryTurn]) -> impl Iterator<Item = u32> {
        let with = self.with(a);
        let places: Vec<V> = if with { Vec::new() } else { self.places(a).into_iter().map(|s| turned(turns, s)).collect() };
        self.own.iter().filter(move |(_, c)| !with && !places.iter().any(|s| near(*s, *c))).map(|(n, _)| *n)
    }

    /// `a` is in the same folder: it cuts each copy before the operation does.
    pub(super) fn with(&self, a: &Ahead) -> bool {
        self.same.contains(&a.name)
    }

    /// `a` cuts each copy in the same way.
    pub(super) fn covers(&self, a: &Ahead) -> bool {
        self.lacks(a, &[]).is_none()
    }
}

/// The places of the path of `name` beside its own one: the enabled copies of its folder.
pub(super) fn shifts(world: &World, name: &str) -> Vec<V> {
    Placing::of(world, name).map_or_else(Vec::new, |p| p.own.into_iter().map(|(_, c)| c).filter(|c| !near(*c, [0.0; 3])).collect())
}

/// Each place of `name` in its folder, also of a copy that is off.
pub(super) fn all_places(world: &World, name: &str) -> Vec<V> {
    let own = folders(world).into_iter().find(|(_, def)| !def.suppressed && def.members.iter().any(|m| m == name));
    own.map_or_else(|| vec![[0.0; 3]], |(_, def)| offsets(&def.kind))
}

/// The places where the path of `name` is cut: its own one, or the enabled copies of its folder.
pub(crate) fn places(world: &World, name: &str) -> Vec<V> {
    numbered_places(world, name).into_iter().map(|(_, c)| c).collect()
}

/// [`places`] with the number of each copy.
pub(crate) fn numbered_places(world: &World, name: &str) -> Vec<(u32, V)> {
    Placing::of(world, name).map_or_else(|| vec![(1, [0.0; 3])], |p| p.own.into_iter().skip(usize::from(p.first_off)).collect())
}

/// The setup that the chain leads to, when it crosses one and declares a block of its own.
pub(super) fn declares(world: &World, chain: &Chain) -> Option<String> {
    let setup = chain.segments.last().filter(|_| chain.crosses())?.setup.clone();
    crate::setup_stock::has_declared_stock(world, setup.as_deref()).then_some(setup).flatten()
}

/// A direction through the turns.
pub(super) fn turned(turns: &[CarryTurn], v: V) -> V {
    let at = |p: V| {
        let q = turns.iter().fold(Point3::new(p[0], p[1], p[2]), |p, t| t.apply(p));
        [q.x, q.y, q.z]
    };
    if turns.is_empty() { v } else { sub(at(v), at([0.0; 3])) }
}

/// The direction that the turns take to `v`: they are rigid.
pub(super) fn back(turns: &[CarryTurn], v: V) -> V {
    [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]].map(|e| turned(turns, e).iter().zip(v).map(|(a, b)| a * b).sum())
}

/// The moves of `a` moved by `v`; none where they cannot be moved.
pub(super) fn moved(a: &Ahead, v: V) -> Option<Ahead> {
    if near(v, [0.0; 3]) {
        return Some(a.clone());
    }
    let mut out = a.clone();
    out.moves = translate(&Toolpath::new(std::mem::take(&mut out.moves)), v).ok()?.moves;
    out.path = v.iter().fold(out.path, |h, v| h.rotate_left(17).wrapping_mul(0x9e37_79b9_7f4a_7c15) ^ v.to_bits());
    if out.radius > 0.0 {
        out.radius += ROUNDING;
    }
    Some(out)
}

/// The box (x0, x1, y0, y1) of the cut of `a` in the frame that the turns lead to.
pub(super) fn reach(a: &Ahead, turns: &[CarryTurn]) -> Option<[f64; 4]> {
    let r = a.radius.max(a.nose.unwrap_or(0.0)).max(a.band);
    let (mut lo, mut hi) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
    let mut put = |x: f64, y: f64, z: f64, r: f64| {
        for (i, v) in [x, y, z].into_iter().enumerate() {
            (lo[i], hi[i]) = (lo[i].min(v - r), hi[i].max(v + r));
        }
    };
    for m in &a.moves {
        put(m.from.x, m.from.y, m.from.z, r);
        put(m.to.x, m.to.y, m.to.z, r);
        if let Some(arc) = &m.arc {
            put(0.5 * (m.from.x + m.to.x), 0.5 * (m.from.y + m.to.y), 0.5 * (m.from.z + m.to.z), r + 2.0 * arc.radius_sweep(m.from, m.to).0);
        }
    }
    let mut out = [f64::INFINITY, f64::NEG_INFINITY, f64::INFINITY, f64::NEG_INFINITY];
    for i in 0..8 {
        let pick = |k: usize| if i >> k & 1 == 0 { lo[k] } else { hi[k] };
        let q = turns.iter().fold(Point3::new(pick(0), pick(1), pick(2)), |p, t| t.apply(p));
        out = [out[0].min(q.x), out[1].max(q.x), out[2].min(q.y), out[3].max(q.y)];
    }
    out.iter().all(|v| v.is_finite()).then_some(out)
}

/// The program ahead as an operation may count on it.
pub(super) enum Credited {
    /// The operations that cut each copy in the same way (all of them outside of a folder).
    Whole(Chain),
    /// What cuts each copy in the same way, with the rest of the program ahead as each copy sees it.
    Copies(Chain, Vec<Seen>),
}

/// What one copy sees of the operations that do not cut them all in the same way, and of the other places of the ones that
/// do; and the plate that it stands on with the first place. The first place has the whole program ahead, at its own place.
pub(super) type Seen = (Chain, Option<Plate>);

/// The program ahead of `name` as each copy of it has it.
///
/// # Errors
/// As [`chain_of`].
pub(super) fn credited(world: &World, name: &str, setup: Option<&str>, with_moves: bool) -> Result<Credited, String> {
    let chain = chain_of(world, name, setup, with_moves)?;
    let Some(p) = Placing::of(world, name) else { return Ok(Credited::Whole(chain)) };
    if whole(&p, &chain) {
        return Ok(Credited::Whole(chain));
    }
    let mut chain = chain;
    if !with_moves {
        for a in chain.segments.iter_mut().flat_map(|s| s.ops.iter_mut()).filter(|a| a.cut && !p.with(a)) {
            load_moves(world, std::slice::from_mut(a));
        }
    }
    let seen = seen_by_each(world, (&p, name, setup), &chain, (&shown_outside(world, &p, name, &chain), &BehindClip::of(world, name, setup)))?;
    let turns = turns_after(&chain);
    for (s, t) in chain.segments.iter_mut().zip(&turns) {
        // A tilted one stays: a grid that cannot be read is refused, as for an operation in no folder.
        s.ops.retain(|a| !a.cut || p.lacks(a, t).is_none() || stock_sim::first_posed(&a.moves).is_some());
    }
    Ok(match seen {
        Some(seen) => Credited::Copies(chain, seen),
        None => Credited::Whole(chain),
    })
}

/// Each operation ahead that cut something cuts each copy in the same way.
fn whole(p: &Placing, chain: &Chain) -> bool {
    chain.segments.iter().zip(turns_after(chain)).all(|(s, t)| s.ops.iter().all(|a| !a.cut || p.lacks(a, &t).is_none()))
}

/// For each setup of the chain, the turns from it to the last one.
pub(super) fn turns_after(chain: &Chain) -> Vec<Vec<CarryTurn>> {
    (0..chain.segments.len()).map(|i| chain.segments[i + 1..].iter().filter_map(|s| s.turn).collect()).collect()
}

/// The places of the program so far, of this folder and of the others, and the ones that only an operation
/// `outside` of the chain shows (#9299, #9356, #9431), that do not surely stand on the part of the first place: each one shows a block (#9270). In the first setup no part is
/// narrower than the uncut block, if that one is `whole`.
fn blocks_of_others(world: &World, p: &Placing, (chain, outside, whole): (&Chain, &[V], bool), turns: &[Vec<CarryTurn>], one_block: impl Fn(V) -> bool, part: &OnePart) -> Vec<V> {
    let ahead = cut_ahead(p, chain, turns, |a| shows(world, a));
    let mut out: Vec<V> = Vec::new();
    for (v, uncut) in p.own.iter().map(|(_, c)| (*c, false)).chain(ahead).chain(outside.iter().map(|v| (*v, !chain.crosses()))) {
        let on_the_first = near(v, [0.0; 3]) || one_block(v) && (whole && uncut || part.holds(v, || true));
        if !on_the_first && !out.iter().any(|o| near(*o, v)) {
            out.push(v);
        }
    }
    out
}

/// What each copy sees beside the operations that cut them all; none where a copy meets nothing but what cuts them all, or where it is too much.
fn seen_by_each(world: &World, (p, name, setup): (&Placing, &str, Option<&str>), chain: &Chain, (outside, behind): (&[V], &BehindClip)) -> Result<Option<Vec<Seen>>, String> {
    let origin = crate::setup::effective(world, chain.origin());
    let block = if chain.crosses() {
        carried_block(world, chain)?
    } else {
        stock_sim::stock_bounds(world, origin.as_deref())
    };
    let Some((lo, hi)) = block else { return Ok(None) };
    let mut block = [lo.x, hi.x, lo.y, hi.y];
    // A block that the setup declares stands past the carried one too (#9073, #9139).
    if let Some(b) = declares(world, chain).and_then(|setup| crate::model::stock_world_aabb_for(world, Some(&setup))) {
        block = [block[0].min(b.min.x), block[1].max(b.max.x), block[2].min(b.min.y), block[3].max(b.max.y)];
    }
    let turns = turns_after(chain);
    let square = stock_sim::stock_box_xy(world, origin.as_deref()).is_some() && turns.iter().flatten().all(|t| !matches!(t, CarryTurn::Tilted(_)));
    if p.own.len() > MOST_COPIES {
        return Ok(None);
    }
    let part = OnePart::of(world, name, setup);
    // The own block can be larger than the one that stands (#9445).
    let one_block = |v: V| p.rounding.in_one_block(v, block) && behind.one_block(v);
    // An own stock can stand where a setup before the chain cut the part (#9809).
    let whole = !super::cuts_behind(world, name, setup);
    let others = blocks_of_others(world, p, (chain, outside, whole), &turns, one_block, &part);
    // One of them can stand where an earlier setup cut the first part. So no copy surely has that cut from the first part only.
    // It can be so where the shift is taken as it is (#9402), for each of the blocks.
    let as_it_is: Vec<V> = others.iter().copied().filter(|v| behind.one_block_as_it_is(*v)).collect();
    let in_the_first = part.is_met_in_its_cut(&as_it_is, block);
    let (mut out, mut work) = (Vec::with_capacity(p.own.len()), 0usize);
    for (_, c) in &p.own {
        let first = near(*c, [0.0; 3]);
        let one = first || !in_the_first && behind.one_block(*c) && part.holds(*c, || true);
        let plate = (square && one).then(|| Plate::of(*c, &others, (block, &p.rounding), lo.z)).flatten();
        // In an earlier setup two uncut blocks could not stand as near as this: what it cut beside this copy was the first part (#9319).
        let first_part_only = !one && in_one_block(*c, block, 1.0);
        if first {
            // The first place: the program ahead as an operation in no folder reads it. So no grid of the copies is under that one.
            let whole = chain.segments.iter().map(|s| Segment { setup: s.setup.clone(), turn: s.turn, ops: s.ops.iter().filter(|a| a.cut).cloned().collect() });
            out.push((Chain { segments: whole.collect() }, plate));
            continue;
        }
        let mut met = false;
        let mut segments = Vec::with_capacity(chain.segments.len());
        for (i, (s, t)) in chain.segments.iter().zip(&turns).enumerate() {
            let earlier = i + 1 < chain.segments.len();
            let mut ops = Vec::new();
            for a in s.ops.iter().filter(|a| a.cut && !p.with(a)) {
                let short = p.lacks(a, t).is_some();
                let Some(r) = reach(a, t) else { continue };
                for place in p.places(a) {
                    let v = sub(turned(t, place), *c);
                    if !short && near(v, [0.0; 3]) {
                        continue; // it cuts them all here: the common chain has it
                    }
                    if r[0] + v[0] > block[1] || r[1] + v[0] < block[0] || r[2] + v[1] > block[3] || r[3] + v[1] < block[2] {
                        continue;
                    }
                    work = work.saturating_add(a.moves.len());
                    if work > MOST_MOVES {
                        return Ok(None);
                    }
                    // Counted, and not laid: so the limit of the work is the same with and without this rule.
                    if earlier && first_part_only && !near(v, [0.0; 3]) {
                        continue;
                    }
                    let Some(a) = moved(a, back(t, v)) else { continue };
                    met = true;
                    ops.push(a);
                }
            }
            segments.push(Segment { setup: s.setup.clone(), turn: s.turn, ops });
        }
        if !met {
            return Ok(None);
        }
        out.push((Chain { segments }, plate));
    }
    Ok(Some(out))
}

/// What the stamp of `name` holds beside the digest of its program ahead: the copies, and all the places where each operation ahead
/// cuts that is not in the same folder. None when there is no such one, so no other stamp moves.
pub(super) fn term(world: &World, name: &str, setup: Option<&str>, chain: &Chain) -> Option<u64> {
    let p = Placing::of(world, name)?;
    let declared = declares(world, chain);
    if declared.is_none() && !chain.ops().any(|a| a.cut && !p.with(a)) {
        return None;
    }
    let mut h = std::hash::DefaultHasher::new();
    if let Some(setup) = declared {
        h.write(b"declared-at-each-copy");
        crate::operation::write_setup_stock(world, Some(&setup), &mut h)?;
    }
    h.write(b"camcraft-pattern-copies-9270");
    write_step(world, &p, name, setup, chain, &mut h);
    super::on_the_table::write(world, name, setup, &mut h);
    let put = |places: &mut dyn Iterator<Item = V>, h: &mut std::hash::DefaultHasher| {
        let all: Vec<V> = places.collect();
        h.write_usize(all.len());
        all.iter().flatten().for_each(|v| h.write_u64(v.to_bits()));
    };
    put(&mut p.own.iter().map(|(_, o)| *o), &mut h);
    let turns = turns_after(chain);
    // One that gets no credit for its cut shows a block too (#9270).
    let shown = cut_ahead(&p, chain, &turns, |a| !a.cut && shows(world, a));
    if !shown.is_empty() {
        put(&mut shown.into_iter().map(|(v, _)| v), &mut h);
    }
    let outside = shown_outside(world, &p, name, chain);
    let ahead = cut_ahead(&p, chain, &turns, |a| shows(world, a)).into_iter().map(|(v, _)| v);
    BehindClip::of(world, name, chain.segments.last().and_then(|s| s.setup.as_deref())).write(world, p.own.iter().map(|(_, c)| *c).chain(outside.iter().copied()).chain(ahead), false, &mut h);
    if !outside.is_empty() {
        h.write(b"blocks-of-later-folders-9299");
        put(&mut outside.into_iter(), &mut h);
    }
    for (s, t) in chain.segments.iter().zip(turns) {
        for a in s.ops.iter().filter(|a| a.cut) {
            h.write_u8(u8::from(p.lacks(a, &t).is_none()));
            // Each place: one that no copy stands at can still make a hole of another copy, and a block stands there (#9270).
            if !p.with(a) {
                put(&mut p.places(a).into_iter(), &mut h);
            }
        }
    }
    Some(h.finish())
}

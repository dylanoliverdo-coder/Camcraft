//! A turn of the part in the vise: a quarter turn about Z, or the part turned over.
//! The stock that follows the part turns with it. Each built-in vise that holds the
//! stock closes on it again where it stands, with the parallels in it. The turn and
//! the refits are one undo step.
//!
//! - **The vise stands, the part turns.** A vise keeps its own turn and its height
//!   under the stock. It goes along its jaws with the middle of the stock.
//! - **What holds the part is what the seat check says** (`seat_check::facts`). A vise
//!   that holds nothing takes no part. Vises that hold one part are judged together.
//! - **Only parallels that CamCraft made for the vise go with it** ([`own_steel`]). Other
//!   steel in it, or parallels that a second vise has too, stop the step by name.
//! - **Refused by name when it cannot be right**: the vise is tilted or does not
//!   touch the stock now, the turned stock is wider than it opens, or the part
//!   would lie at another height in it, or tip. The setup is judged as a whole on a
//!   twin of the document (`rehearsal`) before the document changes.
//! - **On faces, not on edges**: a turn that leaves an edge of the stock at a jaw is refused
//!   ([`vise_edges`](super::vise_edges)).
//! - **Other steel stays** ([`TurnInVise::left`]): the document knows no seat of an
//!   imported fixture (also one that was imported over a vise or a pair), and a plate or a clamp has its own place on the table. The
//!   caller names it.
//! - **A stock that waits for an operation** of an earlier setup is not known yet:
//!   the part turns, nothing else moves, and `seat_check` says so.
//!
//! Provenance: our own composition of this repo's part turn, stock reader and vise
//! fit; holding a part in a vise on parallels is public shop practice.

use flecs_ecs::prelude::World;

use super::rehearsal::{Placed, Rehearsal, placed_in};
use super::vise_edges;
use crate::accessory::Accessory;
use crate::commands::delete_entity::stock_from;
use crate::commands::{AlignPartToSetup, BatchCommand, Command, CommandError, MoveFixture, SetAccessory, SetVise};
use crate::geometry::Aabb;
use crate::held_stock::{self, Foot, Held, Plan, Range, TOL};
use crate::schema::Location;
use crate::seat_check::facts::{On, ViseFact, vise_facts};
use crate::setup_turn::TurnPivot;
use crate::vise::ViseParams;
use crate::vise_print;
use crate::vise_grip::{self, DUST, Rails, around, settled};

/// What the turn did to one vise, as it was and as it is, mm: the caller shows it.
#[derive(Clone, Debug, PartialEq)]
pub struct Closed {
    pub vise: String,
    pub opening: (f64, f64),
    /// How far the top of the stock stands over the jaws.
    pub above: (f64, f64),
    /// Where the lowest face of the stock lies.
    pub low: (f64, f64),
    pub parallels: Option<ClosedPair>,
}

/// The parallels that went with it: real bars, so their height does not change.
#[derive(Clone, Debug, PartialEq)]
pub struct ClosedPair {
    pub name: String,
    pub height: f64,
    pub gap: (f64, f64),
}

/// The part turned, with every vise of the setup closed on it again.
pub struct TurnInVise {
    batch: BatchCommand,
    refitted: Vec<Closed>,
    left: Vec<String>,
    moved: Vec<String>,
}

/// A pair of parallels against both jaws of a vise.
#[derive(Clone)]
struct Pair {
    name: String,
    height: f64,
    rails: Rails,
    /// Its middle across the frame of the vise is that of the jaws.
    at: Location,
}

/// One vise with the stock between its jaws, before the change.
#[derive(Clone)]
pub(super) struct Holding {
    pub(super) name: String,
    params: ViseParams,
    at: Location,
    pair: Option<Pair>,
    /// The middle of the stock along the jaws, its lowest Z, and the Z where it
    /// lies in the vise.
    middle: f64,
    low: f64,
    high: f64,
    seat: f64,
    /// It is not shown to lie flat on what is modelled: no reason to refuse the change.
    tips: bool,
}

/// Where a vise and its pair go.
struct Goes {
    params: ViseParams,
    at: Location,
    plan: Plan,
    /// The faces of the stock between the jaws.
    on: Range,
    pair: Option<(Accessory, Location)>,
}

impl TurnInVise {
    /// Turn the part of `setup` by `deg` (about X, then Y, then Z) from where it lies.
    pub fn new(world: &World, setup: &str, deg: [f64; 3], pivot: TurnPivot) -> Result<Self, CommandError> {
        let turn = AlignPartToSetup::turn_by(world, setup, deg, pivot)?;
        let names: Vec<String> = placed_in(world, Some(setup)).into_iter().map(|p| p.name).collect();
        // Not known yet, or no stock: nothing says where a jaw goes.
        let before = held_stock::standing(world, Some(setup)).ok().flatten();
        let held = before.as_ref().map_or(Ok(Vec::new()), |b| holdings(world, Some(setup), b, |_| true)).map_err(|(_, why)| CommandError::Invalid(why))?;
        let Some(before) = before.filter(|_| !held.is_empty()) else {
            return Ok(Self { batch: BatchCommand::new("turn the part", vec![Box::new(turn)]), refitted: Vec::new(), left: names, moved: Vec::new() });
        };
        let mut r = Rehearsal::of(world, Some(setup));
        r.run(turn);
        let refitted = close(&mut r, Some(setup), &held).map_err(|(_, why)| CommandError::Invalid(vise_edges::with_the_way_out(why)))?;
        vise_edges::after_a_turn(world, &before, r.world(), setup, &names_of(&held)).map_err(CommandError::Invalid)?;
        let moved = r.moved();
        let left = names.into_iter().filter(|n| !moved.contains(n) && !held.iter().any(|h| h.has(n))).collect();
        Ok(Self { batch: BatchCommand::new("turn the part", r.into_steps()), refitted, left, moved })
    }

    /// The vises that closed on the turned stock.
    #[must_use]
    pub fn refitted(&self) -> &[Closed] {
        &self.refitted
    }

    /// The fixtures of the setup that did not move.
    #[must_use]
    pub fn left(&self) -> &[String] {
        &self.left
    }

    /// Each fixture that the step moves or changes.
    #[must_use]
    pub fn moved(&self) -> &[String] {
        &self.moved
    }
}

impl Command for TurnInVise {
    fn apply(&self, world: &World) {
        self.batch.apply(world);
    }

    fn invert(&self, world: &World) {
        self.batch.invert(world);
    }
}

impl Holding {
    fn has(&self, name: &str) -> bool {
        self.name == name || self.pair.as_ref().is_some_and(|p| p.name == name)
    }
}

pub(super) fn names_of(held: &[Holding]) -> Vec<String> {
    held.iter().map(|h| h.name.clone()).collect()
}

/// The vises of `setup` that have the stock `h` between their jaws, of those that `of`
/// takes. A spare one, with nothing in it, is not among them.
///
/// # Errors
/// A vise does not stand right now, by name: nothing says how it stands after a change.
pub(super) fn holdings(world: &World, setup: Option<&str>, h: &Held, of: impl Fn(&str) -> bool) -> Result<Vec<Holding>, (String, String)> {
    let (placed, facts) = (placed_in(world, setup), vise_facts(world, setup));
    let mut out = Vec::new();
    for f in facts.iter().filter(|f| f.built && !f.spare && of(&f.vise)) {
        let bars = own_steel(world, &facts, f).map_err(|why| (f.vise.clone(), why))?;
        out.push(holding(h, f, &placed, bars.as_deref()).map_err(|why| (f.vise.clone(), why))?);
    }
    for v in &mut out {
        let Some(plan) = Plan::of(&v.at) else { continue };
        let (on, also) = (vise_grip::jaws(&v.params), supports(&placed, &v.name));
        let (seat, tips) = lies_at(h, &v.params, &plan, v.pair.as_ref(), on, &also);
        (v.seat, v.tips) = (seat, tips.is_some());
    }
    Ok(out)
}

/// The one thing between the jaws of vise `f` that a step moves with it: a pair with the
/// mark of CamCraft for this vise (`vise_print::owns`), which no other vise has under the
/// part, and which is the stock of no setup: that stock would change with it.
///
/// # Errors
/// Anything else stands in the vise, over the part in it, or at its ends: by name, with
/// the way out.
pub(super) fn own_steel(world: &World, facts: &[ViseFact], f: &ViseFact) -> Result<Option<String>, String> {
    let named = |all: &[&String]| all.iter().map(|n| format!("'{n}'")).collect::<Vec<_>>().join(" and ");
    let foreign: Vec<&String> = f.steel.iter().filter(|n| !vise_print::owns(world, &f.vise, n)).collect();
    if !foreign.is_empty() {
        return Err(format!("{} stand{} in '{}', and CamCraft did not put it there: take it out first", named(&foreign), if foreign.len() > 1 { "" } else { "s" }, f.vise));
    }
    if let Some((n, user)) = f.steel.iter().chain([&f.vise]).find_map(|n| stock_from(world, n).map(|user| (n, user))) {
        return Err(format!("'{n}' is used by {user}: change that stock's source first"));
    }
    if let Some((n, other)) = f.steel.iter().find_map(|n| facts.iter().find(|o| o.vise != f.vise && o.steel.contains(n)).map(|o| (n, o))) {
        return Err(format!("'{n}' stands in '{}' too: take it out first", other.vise));
    }
    match f.steel.as_slice() {
        [] => Ok(None),
        [one] => Ok(Some(one.clone())),
        more => Err(format!("{} stand in '{}': take one of them out first", named(&more.iter().collect::<Vec<_>>()), f.vise)),
    }
}

fn holding(h: &Held, f: &ViseFact, placed: &[Placed], bars: Option<&str>) -> Result<Holding, String> {
    let named = |why: &str| format!("'{}' {why}", f.vise);
    let v = placed.iter().find(|p| p.name == f.vise).ok_or_else(|| named("is not there"))?;
    let p = v.def.vise.as_ref().ok_or_else(|| named("is not a built-in vise"))?;
    if v.def.plate.mount.is_some() {
        return Err(named("stands on the grid of a plate: take it off, turn the part, and place it again"));
    }
    let plan = Plan::of(&v.at).ok_or_else(|| named("is tilted: stand it upright first"))?;
    let all = h.whole()?;
    let jaws = vise_grip::jaws(p);
    let pair = match placed.iter().find(|o| bars == Some(o.name.as_str())) {
        None => None,
        Some(o) => Some(against_both(p, &plan, o).ok_or_else(|| format!("'{}' in '{}' does not stand against both jaws: take it out first", o.name, v.name))?),
    };
    // An opening that is not the stock's is the user's own, or the stock changed:
    // it is not written over.
    let open = jaws.1 - jaws.0;
    if f.seat.is_none() && f.wide.is_none_or(|w| (open - w).abs() > h.tol) {
        let wide = f.wide.map_or_else(String::new, |w| format!(" (open {open:.3} mm, and the stock there is {w:.3} mm)"));
        return Err(named(&format!("does not touch the stock now{wide}, and its opening is not changed here: open it to the stock or put the part in the vise first")));
    }
    if let Some(found) = f.held() {
        return Err(format!("'{}': {}. Put the part in the vise first", found.fixture, found.what));
    }
    match f.seat.as_ref().map(|s| &s.on) {
        None => return Err(named("does not touch the stock now: put the part in the vise first")),
        Some(On::Hangs) => return Err(named("holds the part with nothing under it, by your word for this height: put the part in the vise first")),
        Some(_) => {}
    }
    let middle = plan.local(0.5 * (all.min.x + all.max.x), 0.5 * (all.min.y + all.max.y)).0;
    Ok(Holding { name: v.name.clone(), params: p.clone(), at: v.at, pair, middle, low: all.min.z, high: all.max.z, seat: all.min.z, tips: false })
}

/// `o` as a pair of parallels that stands along the jaws of vise `p`, against both.
fn against_both(p: &ViseParams, plan: &Plan, o: &Placed) -> Option<Pair> {
    let Some(Accessory::Parallels { height, thickness, length, spacing }) = o.def.accessory.clone().filter(|_| o.built) else { return None };
    let (jaws, (along, across)) = (vise_grip::jaws(p), plan.local(o.at.pos.x, o.at.pos.y));
    let there = (spacing + 2.0 * thickness - p.opening).abs() <= TOL && (across - 0.5 * (jaws.0 + jaws.1)).abs() <= TOL;
    (there && Plan::of(&o.at)?.parallel_to(plan)).then(|| Pair { name: o.name.clone(), height, rails: Rails { thickness, length, along }, at: o.at })
}

/// What the other vises of the setup give the part to lie on, as the seat check takes
/// it: their floors, and the parallels in them.
pub(super) fn supports(placed: &[Placed], but: &str) -> Vec<(Plan, Foot)> {
    let mut out = Vec::new();
    for v in placed.iter().filter(|v| v.built && v.name != but) {
        let (Some(p), Some(plan)) = (v.def.vise.as_ref(), Plan::of(&v.at)) else { continue };
        out.push((plan, (around(0.0, p.width), vise_grip::jaws(p))));
        let bars = placed.iter().filter_map(|o| against_both(p, &plan, o));
        out.extend(bars.flat_map(|b| b.rails.feet(vise_grip::jaws(p))).map(|foot| (plan, foot)));
    }
    out
}

/// The Z where the stock lies in the vise, on its floor or on the pair in it, and why
/// it does not lie there right, with `also` under it too.
fn lies_at(h: &Held, p: &ViseParams, plan: &Plan, pair: Option<&Pair>, on: Range, also: &[(Plan, Foot)]) -> (f64, Option<String>) {
    let (right, low) = match pair {
        Some(pair) => (pair.rails.seat(h, plan, on, also), pair.rails.lowest(h, plan, on)),
        None => (vise_grip::floor_seat(h, p, plan, 0.0, on, also), h.heights(plan, (around(0.0, p.width), on)).map(|r| r.0)),
    };
    match right {
        Ok(z) => (z, None),
        Err(why) => (low.unwrap_or(f64::NAN), Some(why)),
    }
}

/// Close each of `held` on the stock that the steps so far left in `r`, and judge the
/// setup.
///
/// # Errors
/// The vise at fault, and why, by name.
pub(super) fn close(r: &mut Rehearsal, setup: Option<&str>, held: &[Holding]) -> Result<Vec<Closed>, (String, String)> {
    let first = || held.first().map_or_else(String::new, |h| h.name.clone());
    let stock = held_stock::standing(r.world(), setup).and_then(|h| h.ok_or_else(|| "the setup has no stock".to_owned()));
    let h = stock.map_err(|why| (first(), format!("'{}' cannot hold the new stock: {why}", first())))?;
    let all = h.whole().map_err(|why| (first(), why))?;
    let refused = |v: &Holding, why: String| (v.name.clone(), format!("'{}' cannot hold the new stock: {why}", v.name));
    let (mut out, mut there) = (Vec::new(), Vec::new());
    for v in held {
        let to = goes(&h, &all, v).map_err(|why| refused(v, why))?;
        out.push(run(r, &all, v, &to).map_err(|e| refused(v, plain(&e)))?);
        there.push(to);
    }
    for (v, now) in held.iter().zip(&there) {
        vise_edges::on_faces(&h, &now.params, &now.plan, now.at.pos.z).map_err(|why| refused(v, why))?;
    }
    // The vises have their places: what they give the part to lie on, all together.
    let placed = placed_in(r.world(), setup);
    for (v, now) in held.iter().zip(&there) {
        let (seat, why) = lies_at(&h, &now.params, &now.plan, v.pair.as_ref(), now.on, &supports(&placed, &v.name));
        if let Some(why) = why.filter(|_| !v.tips) {
            return Err(refused(v, why));
        }
        let off = ((seat - all.min.z) - (v.seat - v.low)).abs();
        if off.is_nan() || off > h.tol {
            return Err(refused(v, format!("it would lie {off:.3} mm higher or lower in the vise: place the vise again after the change")));
        }
    }
    r.settle(&names_of(held));
    r.wrong(&names_of(held)).map_or(Ok(out), |(at, why)| {
        let vise = held.iter().find(|v| v.has(&at)).map_or_else(first, |v| v.name.clone());
        Err((vise.clone(), format!("'{vise}' cannot hold the new stock: {why}")))
    })
}

fn plain(e: &CommandError) -> String {
    if let CommandError::Invalid(why) = e { why.clone() } else { e.to_string() }
}

/// Where vise `v` stands on the stock `h`, and its pair.
fn goes(h: &Held, all: &Aabb, v: &Holding) -> Result<Goes, String> {
    let up = all.min.z - v.low;
    let raised = |at: Location, along: f64, plan: &Plan| {
        let (to, from) = (plan.world(along, 0.0), plan.world(0.0, 0.0));
        let mut at = at;
        (at.pos.x, at.pos.y, at.pos.z) = (at.pos.x + to.0 - from.0, at.pos.y + to.1 - from.1, at.pos.z + up);
        at
    };
    let plan = Plan::of(&v.at).ok_or("it is tilted")?;
    let along = plan.local(0.5 * (all.min.x + all.max.x), 0.5 * (all.min.y + all.max.y)).0 - v.middle;
    let stood = raised(v.at, along, &plan);
    let plan = Plan::of(&stood).ok_or("it is tilted")?;
    let z = (stood.pos.z, stood.pos.z + vise_grip::jaw_reach(&v.params));
    let on = h.faces(&plan, z, around(0.0, v.params.jaw_width))?.ok_or("its jaws do not reach it")?;
    let (mut params, at) = vise_grip::closed_on(&v.params, &plan, &stood, on);
    // The last bit of a sum is no move.
    let at = settled(at, v.at);
    if (params.opening - v.params.opening).abs() <= DUST {
        params = v.params.clone();
    }
    params.check()?;
    let pair = v.pair.as_ref().map(|pair| {
        let Rails { thickness, length, along } = pair.rails;
        let bars = Accessory::Parallels { height: pair.height, thickness, length, spacing: params.opening - 2.0 * thickness };
        bars.check().map_err(|why| format!("the parallels do not fit in it: {why}"))?;
        let mut to = raised(pair.at, 0.0, &plan);
        (to.pos.x, to.pos.y) = plan.world(along, 0.5 * (on.0 + on.1));
        Ok::<_, String>((bars, settled(to, pair.at)))
    });
    Ok(Goes { params, at, plan, on, pair: pair.transpose()? })
}

/// Bring vise `v` there, and say what changes.
fn run(r: &mut Rehearsal, all: &Aabb, v: &Holding, to: &Goes) -> Result<Closed, CommandError> {
    if to.params != v.params {
        r.run(SetVise::new(r.world(), &v.name, to.params.clone())?);
    }
    r.run(MoveFixture::locating(r.world(), &v.name, to.at)?);
    let reach = vise_grip::jaw_reach(&v.params);
    let mut said = Closed {
        vise: v.name.clone(),
        opening: (v.params.opening, to.params.opening),
        above: (v.high - v.at.pos.z - reach, all.max.z - to.at.pos.z - reach),
        low: (v.low, all.min.z),
        parallels: None,
    };
    if let (Some(pair), Some((bars, at))) = (&v.pair, &to.pair) {
        let gap = |open: f64| open - 2.0 * pair.rails.thickness;
        if to.params != v.params {
            r.run(SetAccessory::new(r.world(), &pair.name, bars.clone())?);
        }
        r.run(MoveFixture::locating(r.world(), &pair.name, *at)?);
        said.parallels = Some(ClosedPair { name: pair.name.clone(), height: pair.height, gap: (gap(v.params.opening), gap(to.params.opening)) });
    }
    Ok(said)
}

/// A self-centering vise with a grip step `deep` mm high in its jaws.
#[cfg(test)]
pub(super) fn grip_step(deep: f64) -> ViseParams {
    let mut all = crate::vise::presets().map(|s| s.half_open());
    let mut p = all.find(|p| matches!(p.style, crate::vise::ViseStyle::SelfCentering(_)) && p.max_opening >= 100.0).expect("a self-centering vise");
    if let crate::vise::ViseStyle::SelfCentering(sc) = &mut p.style {
        (sc.lip_height, sc.lip_depth, sc.grip_depth, sc.grip_width) = (0.0, 0.0, deep, 1.5);
    }
    p
}

#[cfg(test)]
#[path = "vise_refit_tests.rs"]
mod tests;

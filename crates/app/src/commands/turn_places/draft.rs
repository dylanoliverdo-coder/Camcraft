//! The places of an open operation page follow the part as the places of the
//! stored operation do: the page and the operation that it was read from
//! belong to one lie of the part.
//! Provenance: our own turn and paste laws of the stored places (#8412).

use flecs_ecs::prelude::World;

use super::block_side::Block;
use super::bodies::{self, Part};
use super::ground::{Ground, ON};
use super::holes::{Recognised, on_its_source, onto_stored, owners};
use super::lays::Lays;
use super::landing::{reach, stays_on_a_hole};
use super::lost::{Lost, marks, points};
use super::carry_points;
use crate::geo2d::Point2;
use crate::operation::{JetTabsOp, OpParams, SinkerSideBurnOp, SrcRef, Tilt};
use crate::project::params_to_json;
use crate::schema::{Location, Operation};

/// The source on which the places of a page were made, and how each of its bodies
/// lies, in the two frames that a place can be in: the page can switch the tilted
/// plane on or off before it is applied. Each `op` here is the stored operation with that
/// source, but for [`Self::of`] and [`Self::owns`].
#[derive(Clone, Debug)]
pub struct PagePlaces {
    src: SrcRef,
    lays: Lays,
    block: Block,
    part: Part,
    /// A new version of the part has the pose of the old one (#8811).
    ground: Ground,
}

impl PagePlaces {
    #[must_use]
    pub fn of(world: &World, op: &Operation) -> Self {
        let part = bodies::part_of(world, op, op.setup.as_deref());
        Self { src: op.src.clone(), lays: Lays::of(world, op, &part), block: Block::of(world, op, &part), part, ground: Ground::of(world, op) }
    }

    fn now(&self, world: &World, op: &Operation) -> Self {
        let part = bodies::part_now(world, op, &self.part);
        Self { src: op.src.clone(), lays: self.lays.now(world, op, &part), block: Block::of(world, op, &part), part, ground: Ground::of(world, op) }
    }

    #[must_use]
    pub fn src(&self) -> &SrcRef {
        &self.src
    }

    /// Whether the source of `op` is the same part by another name: a stock round
    /// it, or its edges. Another part that has a hole at the same place is not.
    #[must_use]
    pub fn owns(&self, world: &World, op: &Operation) -> bool {
        matches!(self.part, Part::One(_)) && bodies::part_of(world, op, op.setup.as_deref()) == self.part
    }

    /// Whether the page has a place that `base` does not have, or has not.
    #[must_use]
    pub fn pending(base: &OpParams, mine: &OpParams) -> bool {
        let mut same = mine.clone();
        take_places(&mut same, base);
        same != *mine
    }

    /// The page got a new place under the source of `op`, and its places are of the
    /// source before: the others of them (those that `before` has) have to lie on
    /// this source too, else they are lost.
    #[must_use]
    pub fn adopt(world: &World, op: &Operation, before: &OpParams, base: &OpParams, mine: &mut OpParams) -> Lost {
        let lost = super::landing::judged(world, &Operation { params: mine.clone(), ..op.clone() }, before, base);
        take_lost(mine, base, lost);
        lost
    }

    /// Another door gave the operation another Source with places of its own. Each
    /// kind that the user did not touch is the one of the document, on the page and
    /// on what it was read from: it is no edit of the page.
    pub fn untouched(stored: &OpParams, base: &mut OpParams, mine: &mut OpParams) {
        if mine.kind() != stored.kind() || base.kind() != stored.kind() {
            return;
        }
        let Lost([holes, start, exit, tabs, points]) = Lost::between(base, mine);
        let rest = !(tabs || points);
        let same = Lost([!holes, !start, !exit, rest, rest]);
        take_lost(base, stored, same);
        take_lost(mine, stored, same);
    }

    /// Whether a body of the source lies in another way now, or has other outlines, or the
    /// tilted plane of the stored operation is not the one of `base`.
    #[must_use]
    pub fn moved(&self, world: &World, op: &Operation, base: &OpParams) -> bool {
        let now = self.now(world, op);
        self.part != now.part || self.lays != now.lays || self.ground.differs(&now.ground) || base.tilt() != op.params.tilt()
    }

    /// The bodies on which the places of the page lie, and the one move that they
    /// made. `None`: a place is on none of them, or the bodies went apart.
    fn way(&self, now: &Self, world: &World, op: &Operation, mine: &OpParams) -> Option<(Vec<String>, Location)> {
        let (all, tilted) = (self.lays.names(), mine.tilt().is_some());
        let reach = reach(world, op);
        // The first and the last hole of a list lie on a hole of it. A start, an exit
        // or a tab beside the block can be on its side.
        let of_a_hole = |k: usize| k < 2 && stays_on_a_hole(mine);
        let beside = |k: usize, p: Point2| !of_a_hole(k) && self.block.near(p, if k < 3 { reach } else { ON });
        if let Some(step) = self.lays.together(&now.lays, &all, tilted) {
            // The block can stay while all the bodies in it make one move.
            let none = || marks(mine).is_none_or(|all| !all.iter().enumerate().any(|(k, all)| all.iter().any(|p| beside(k, *p))));
            if step == Location::default() || self.block.went(&now.block, step) || none() {
                return Some((all, step));
            }
        }
        let (mut names, mut on_block) = (Vec::new(), false);
        for (k, p) in marks(mine)?.into_iter().enumerate().flat_map(|(k, all)| all.into_iter().map(move |p| (k, p))) {
            let block = beside(k, p);
            let under = if of_a_hole(k) || self.ground.takes(&self.lays, p, reach) { self.ground.under(&self.lays, p) } else { Vec::new() };
            if under.is_empty() && !block {
                return None;
            }
            on_block |= block;
            names.extend(under.into_iter().map(str::to_owned));
        }
        let steps: Vec<_> = all.iter().filter_map(|n| Some((n.clone(), self.lays.step(&now.lays, n, tilted)?))).collect();
        names.extend(owners(world, op, mine, &steps)?);
        names.sort_unstable();
        names.dedup();
        // What is on the block stays while the block does.
        if on_block && !(self.block.known() && self.block == now.block) {
            return None;
        }
        // On the block alone, or the user took every place off the page.
        if names.is_empty() {
            return Some((all, Location::default()));
        }
        let step = self.lays.together(&now.lays, &names, tilted)?;
        (!on_block || step == Location::default()).then_some((names, step))
    }

    /// THE QUESTION of each pending place: does it lie on its source as it is
    /// now? `there` has the places after the carry. A body or a drawing that did
    /// not change answers yes; else each hole has to be a hole of it, and the
    /// outline nearest to each point has to be the one that was there.
    fn lies(&self, now: &Self, world: &World, op: &Operation, there: &OpParams) -> bool {
        now.part == self.part
            && (!self.ground.differs(&now.ground)
                || on_its_source(world, &Operation { params: there.clone(), ..op.clone() })
                    && points(there).is_some_and(|at| self.ground.holds(&now.ground, &now.lays, &at)))
    }

    /// Move the page (`mine`) to where its source lies now. The places of a page
    /// are one: when one of them is pending, all of them are the page's, and
    /// `base`, the operation that the page was read from, says so to the merge.
    /// The answer names the pending places that do not lie on their source any
    /// more: the page has the stored ones, and its edit makes the post wait.
    #[must_use]
    pub fn follow(&self, world: &World, op: &Operation, base: &mut OpParams, mine: &mut OpParams) -> Lost {
        let stored = &op.params;
        // Another kind of operation: the merge drops the edits by itself.
        if mine.kind() != stored.kind() || base.kind() != stored.kind() {
            return Lost::default();
        }
        let mut lost = Lost::default();
        if Self::pending(base, mine) {
            let now = self.now(world, op);
            let way = self.way(&now, world, op, mine);
            let carried = |p: &OpParams| {
                let (names, delta) = way.as_ref()?;
                let mut p = p.clone();
                if *delta != Location::default() {
                    let whole = Recognised::on(world, op, names, &p, *delta).carry(&mut p, *delta) && carry_points(&mut p, *delta).is_ok();
                    onto_stored(&mut p, stored);
                    return whole.then_some(p);
                }
                Some(p)
            };
            let read = carried(base);
            // In another plane a number is another place. A plane that went along
            // with its part is the same one.
            let same_plane = base.tilt() == stored.tilt() || read.as_ref().is_some_and(|r| near_tilt(r.tilt(), stored.tilt()));
            if let Some(there) = same_plane.then(|| carried(mine)).flatten().filter(|there| self.lies(&now, world, op, there)) {
                *mine = there;
                // The stored places went the same way: each one that the user
                // did not touch is no edit.
                match read.filter(|read| same_places(read, stored)) {
                    Some(read) => *base = read,
                    None => take_places(base, stored),
                }
                return lost;
            }
            lost = Lost::between(base, mine);
        }
        take_places(mine, stored);
        take_places(base, stored);
        lost
    }
}

fn near_tilt(a: Option<Tilt>, b: Option<Tilt>) -> bool {
    a.zip(b).is_some_and(|(a, b)| Tilt { origin: b.origin, ..a } == b && a.origin.iter().zip(b.origin).all(|(a, b)| (a - b).abs() <= 1e-6))
}

/// Whether the places are equal, but for the hair of two carries.
fn same_places(a: &OpParams, stored: &OpParams) -> bool {
    fn near(a: &serde_json::Value, b: &serde_json::Value) -> bool {
        use serde_json::Value::{Array, Number, Object};
        match (a, b) {
            (Number(a), Number(b)) => a.as_f64().zip(b.as_f64()).is_some_and(|(a, b)| (a - b).abs() <= 1e-6),
            (Array(a), Array(b)) => a.len() == b.len() && a.iter().zip(b).all(|(a, b)| near(a, b)),
            (Object(a), Object(b)) => a.len() == b.len() && a.iter().all(|(k, a)| b.get(k).is_some_and(|b| near(a, b))),
            _ => a == b,
        }
    }
    let mut there = a.clone();
    take_places(&mut there, stored);
    near(&params_to_json(a), &params_to_json(&there))
}

/// Each place as the stored operation has it; the numbers of the page stay.
pub(super) fn take_places(p: &mut OpParams, now: &OpParams) {
    take_holes(p, now);
    clear_refused(p, now);
    if let Some(tilt) = p.tilt_slot() {
        *tilt = now.tilt();
    }
    if let Some(picks) = p.path_picks_mut() {
        *picks = now.path_picks();
    }
    take_points(p, now);
}

pub(super) fn take_holes(p: &mut OpParams, now: &OpParams) {
    match (p, now) {
        (OpParams::Drill { holes, cross, .. }, OpParams::Drill { holes: h, cross: c, .. }) => {
            holes.clone_from(h);
            cross.clone_from(c);
        }
        (OpParams::Bore { holes, .. }, OpParams::Bore { holes: h, .. }) | (OpParams::Thread { holes, .. }, OpParams::Thread { holes: h, .. }) => holes.clone_from(h),
        _ => {}
    }
}

/// The lost kinds alone, as the stored operation has them. The points and the
/// tabs go together: they are in one record.
pub(super) fn take_lost(p: &mut OpParams, now: &OpParams, lost: Lost) {
    let [holes, start, exit, tabs, points] = lost.0;
    if holes {
        take_holes(p, now);
    }
    if tabs || points {
        clear_refused(p, now);
        take_points(p, now);
    }
    let Some(picks) = p.path_picks_mut() else { return };
    let there = now.path_picks();
    if start {
        picks.start.clone_from(&there.start);
    }
    if exit {
        picks.exit.clone_from(&there.exit);
    }
    if tabs || points {
        picks.tabs.clone_from(&there.tabs);
    }
}

/// The places that `carry_points` refuses by name, as the stored operation has
/// them.
fn clear_refused(p: &mut OpParams, now: &OpParams) {
    if let (Some(a), Some(b)) = (p.links_mut(), now.links())
        && a.approach.typed_hole.is_some()
    {
        a.approach.typed_hole = b.approach.typed_hole;
        a.approach.predrilled = b.approach.predrilled;
    }
    match (p, now) {
        (OpParams::Trace { edge: Some(edge), .. }, OpParams::Trace { edge: b, .. }) => edge.keep = b.as_ref().and_then(|e| e.keep),
        (OpParams::RotaryGuided { axial_window: a, .. }, OpParams::RotaryGuided { axial_window: b, .. }) => a.clone_from(b),
        (OpParams::Pocket { corner_relief: a, .. }, OpParams::Pocket { corner_relief: b, .. })
        | (OpParams::Offset2D { corner_relief: a, .. }, OpParams::Offset2D { corner_relief: b, .. })
        | (OpParams::Adaptive2D { corner_relief: a, .. }, OpParams::Adaptive2D { corner_relief: b, .. }) => a.overrides.clone_from(&b.overrides),
        // The widths, the tolerances and the conditions beside them stay.
        (OpParams::WireContour(a), OpParams::WireContour(b)) => {
            if let Some(tabs) = a.tabs.as_mut().filter(|t| !t.at.is_empty()) {
                tabs.at = b.tabs.as_ref().map_or_else(Vec::new, |t| t.at.clone());
            }
            if let Some(four) = a.four_axis.as_mut().filter(|f| !f.sync.is_empty()) {
                four.sync = b.four_axis.as_ref().map_or_else(Vec::new, |f| f.sync.clone());
            }
        }
        (OpParams::PlasmaProfile(a), OpParams::PlasmaProfile(b)) => take_tabs(a.tabs.as_mut(), b.tabs.as_ref()),
        (OpParams::LaserProfile(a), OpParams::LaserProfile(b)) => take_tabs(a.tabs.as_mut(), b.tabs.as_ref()),
        (OpParams::WaterjetProfile(a), OpParams::WaterjetProfile(b)) => take_tabs(a.tabs.as_mut(), b.tabs.as_ref()),
        _ => {}
    }
}

fn take_tabs(page: Option<&mut JetTabsOp>, stored: Option<&JetTabsOp>) {
    if let Some(tabs) = page.filter(|t| t.carries_xy()) {
        let JetTabsOp { at, overrides, suppress, .. } = stored.cloned().unwrap_or_default();
        (tabs.at, tabs.overrides, tabs.suppress) = (at, overrides, suppress);
    }
}

/// The points that are fields of the kind.
fn take_points(p: &mut OpParams, now: &OpParams) {
    match (p, now) {
        (OpParams::Circular { center, .. }, OpParams::Circular { center: n, .. }) => *center = *n,
        (OpParams::Slot { a, b, .. }, OpParams::Slot { a: x, b: y, .. }) | (OpParams::TrochoidalSlot { a, b, .. }, OpParams::TrochoidalSlot { a: x, b: y, .. }) => (*a, *b) = (*x, *y),
        (OpParams::SlotUndercut(a), OpParams::SlotUndercut(b)) => (a.a, a.b, a.bulge) = (b.a, b.b, b.bulge),
        (OpParams::PlasmaProfile(a), OpParams::PlasmaProfile(b)) => a.rules.actions.clone_from(&b.rules.actions),
        (OpParams::LaserProfile(a), OpParams::LaserProfile(b)) => a.rules.actions.clone_from(&b.rules.actions),
        (OpParams::WaterjetProfile(a), OpParams::WaterjetProfile(b)) => a.rules.actions.clone_from(&b.rules.actions),
        (OpParams::Probe { target, dir, .. }, OpParams::Probe { target: n, dir: d, .. }) => {
            target.clone_from(n);
            dir.clone_from(d);
        }
        (OpParams::SinkerBurn(a), OpParams::SinkerBurn(b)) | (OpParams::SinkerSideBurn(SinkerSideBurnOp { burn: a, .. }), OpParams::SinkerSideBurn(SinkerSideBurnOp { burn: b, .. })) => {
            (a.x, a.y) = (b.x, b.y);
            a.cavity_outline.clone_from(&b.cavity_outline);
        }
        _ => {}
    }
}

#[cfg(test)]
#[path = "draft_tests.rs"]
mod tests;

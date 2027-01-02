//! One operation in the read of the spindle nose ([`super::nose_in_stock`], #10179): its path at each place of the program, over the stock
//! that stands there. Provenance: our own design; no vendor material consulted.

use std::cell::OnceCell;

use flecs_ecs::prelude::World;

use super::nose_in_stock::{COPY, Found, NO_NUMBER};
use super::nose_in_stock_field::{NO_CARRY, covering, is_box, mesh_grid};
use super::tilted_retract::moved;
use crate::cl::{ArcPlane, Toolpath};
use crate::geometry::{Point3, Triangle};
use crate::rest::CopiesAhead;
use crate::stock_sim::{Dexel, TiltRead};
use crate::verify::{Nose, NoseHit, NoseRead, OwnCut};

type V = [f64; 3];

/// How often the cell is halved where the nose is near the stock.
const HALVINGS: i32 = 3;
/// A cell this fine is not halved again, mm.
const FINE: f64 = 0.1;
/// The most moves of all copies, each with the others, that are read one by one.
const MOST_WORK: usize = 2_000_000;

const THIN: &str = "the nose is closer to the stock than its cells can tell, or a thin fin can stand beside it";

/// What the read of one stock says.
#[derive(Clone, Copy, PartialEq)]
enum Seen {
    /// Proven.
    Clear,
    /// No hit is found, and no proof that there is none.
    Unsure,
    Hit(NoseHit, bool),
}

pub(super) struct Job<'a> {
    pub(super) world: &'a World,
    pub(super) op_name: &'a str,
    pub(super) setup: Option<&'a str>,
    pub(super) path: &'a Toolpath,
    pub(super) nose: Nose,
    pub(super) own_cut: Option<OwnCut>,
    pub(super) own: &'a [Triangle],
    /// The corners of the stock that an earlier setup in the same hold left.
    pub(super) standing: &'a [Point3],
    pub(super) radius: f64,
    /// The number of the place in the folder that the path is moved to, and what the folders cut before it at other places, read when it
    /// is asked for. `None`: the read is not the one of a place on the first plate.
    pub(super) copies: Option<(usize, OnceCell<Result<CopiesAhead, String>>)>,
}

impl Job<'_> {
    /// Each place of the program where the operation is cut (`places`). `beside`: the blocks that are not proved to be the first one.
    ///
    /// A place on the first plate meets that plate less all that the program cut before it, so a hit there is one.
    pub(super) fn at_each_place(&self, places: &[V], beside: &[V]) -> Found {
        let in_full = read_in_full(places.len(), self.path.moves.len());
        let mut out = Found::Clear;
        for (n, (k, p)) in places.iter().enumerate().filter(|(_, p)| !beside.contains(p)).enumerate() {
            let path = shifted(self.path, *p);
            let there = Job { path: &path, copies: Some((k, OnceCell::new())), ..self.whole() };
            match crate::rest::as_cut(|| there.on_the_plate(n < in_full)) {
                Found::Clear => {}
                hold @ Found::Hold(..) => return hold,
                unread if out == Found::Clear => out = unread,
                Found::Unread(_) => {}
            }
        }
        if out == Found::Clear && !self.clear_of_the_blocks(places, beside) { Found::Unread(COPY.into()) } else { out }
    }

    /// The same job with no copies ahead: each cut counts at its own place.
    fn whole(&self) -> Job<'_> {
        Job { copies: None, ..*self }
    }

    /// `in_full`: over the stock that stands there. Else the uncut block can clear the place, and nothing holds it.
    fn on_the_plate(&self, in_full: bool) -> Found {
        if !in_full {
            let clear = self.standing.is_empty() && matches!(self.uncut(), Ok(Some(Seen::Clear)));
            return if clear { Found::Clear } else { Found::Unread(COPY.into()) };
        }
        match self.in_the_program() {
            // A copy that is not read can have taken the wall away.
            Found::Hold(..) if self.copies().map_or(true, |c| c.is_some_and(|c| c.lost)) => Found::Unread(COPY.into()),
            found => found,
        }
    }

    fn copies(&self) -> Result<Option<&CopiesAhead>, String> {
        let read = self.copies.as_ref().map(|(k, c)| c.get_or_init(|| CopiesAhead::of(self.world, self.op_name, self.setup, *k)));
        read.map(|c| c.as_ref().map_err(Clone::clone)).transpose()
    }

    /// `dex` less the cuts of the other copies ahead.
    fn less_copies(&self, dex: Dexel) -> Result<Dexel, String> {
        match self.copies()? {
            Some(copies) => copies.cut(dex),
            None => Ok(dex),
        }
    }

    /// Is the nose surely clear of what `dex` covers, less the sure cuts of the other copies ahead?
    fn surely_with_copies(&self, dex: Dexel) -> bool {
        self.surely(&dex) || self.copies().ok().flatten().filter(|c| !c.is_empty()).and_then(|c| c.surely_cut(dex).ok()).is_some_and(|dex| self.surely(&dex))
    }

    fn in_the_program(&self) -> Found {
        let own = self.own_block();
        if self.standing.is_empty() {
            return own;
        }
        // #9164: a setup in the hold of the one before it stands in the stock of that one.
        match self.read(true, |r| self.sure_of_the_standing(r), |r| self.standing(r)) {
            Ok(Some(Seen::Clear)) if own == Found::Clear => own,
            // The setup says that its block is uncut, and the program cut it before.
            Ok(Some(Seen::Clear | Seen::Unsure)) if own != Found::Clear => Found::Unread("an earlier setup in the same hold cut the stock".into()),
            Ok(Some(seen)) => said(seen),
            Ok(None) | Err(_) if own == Found::Clear => Found::Unread("the stock of an earlier setup in the same hold cannot be read".into()),
            Ok(None) | Err(_) => own,
        }
    }

    /// The block of the setup: uncut, then after the cuts ahead.
    fn own_block(&self) -> Found {
        if covering(self.own, self.radius).is_ok_and(|dex| self.surely(&dex)) {
            return Found::Clear;
        }
        let judged = super::carried_stock::judged(self.world, self.op_name, self.setup, self.radius);
        if judged.map_or(true, |j| j.distrust_prior) {
            return self.uncut_or(|_| Found::Unread(NO_CARRY.into()));
        }
        let turned = crate::rest::crosses_setup(self.world, self.op_name, self.setup);
        match self.read(turned, |r| self.sure_after_the_cuts(r), |r| self.ahead(r)) {
            Ok(None) => self.uncut_or(said),
            Ok(Some(seen)) => said(seen),
            // More is cut than the program cuts, and the nose is in the stock.
            Err(why) => self.uncut_or(|_| match self.read(turned, |_| false, |r| self.ahead_with_suppressed(r)) {
                Ok(Some(hit @ Seen::Hit(_, false))) => said(hit),
                _ => Found::Unread(format!("the stock after the cuts ahead cannot be read: {why}")),
            }),
        }
    }

    /// Clear where the uncut block is clear, else what `more` says.
    fn uncut_or(&self, more: impl Fn(Seen) -> Found) -> Found {
        match self.uncut() {
            Ok(Some(Seen::Clear)) | Ok(None) => Found::Clear,
            Ok(Some(seen)) => more(seen),
            Err(why) => Found::Unread(why),
        }
    }

    fn ahead(&self, r: f64) -> Result<Option<Dexel>, String> {
        match crate::rest::posted_plan(self.world, self.op_name, self.setup, r)? {
            Some(plan) => self.less_copies(plan.simulate()?).map(Some),
            // Only the other copies of a folder cut.
            None if self.copies()?.is_some_and(|c| !c.is_empty()) => self.less_copies(mesh_grid(self.own, r)?).map(Some),
            None => Ok(None),
        }
    }

    /// [`Self::ahead`] with the cuts of the suppressed operations too.
    fn ahead_with_suppressed(&self, r: f64) -> Result<Option<Dexel>, String> {
        crate::rest::prior_plan(self.world, self.op_name, self.setup, r)?.map(|plan| self.less_copies(plan.simulate()?)).transpose()
    }

    /// The stock of the setups before in the same hold, less the cuts ahead in this one.
    fn standing(&self, r: f64) -> Result<Option<Dexel>, String> {
        let Some(grid) = crate::rest::standing_stock(self.world, self.op_name, self.setup, r, TiltRead::Covering)? else { return Ok(None) };
        crate::rest::SharedCuts::of(self.world, self.op_name, self.setup)?.cut(grid).and_then(|dex| self.less_copies(dex)).map(Some)
    }

    /// Is the nose surely clear of the box round that stock, less the cuts ahead in this setup?
    fn sure_of_the_standing(&self, r: f64) -> bool {
        let cuts = crate::rest::SharedCuts::of(self.world, self.op_name, self.setup);
        self.sure_box(r).is_some_and(|dex| self.surely(&dex) || cuts.and_then(|cuts| cuts.cut(dex)).is_ok_and(|dex| self.surely_with_copies(dex)))
    }

    /// The box round the stock that an earlier setup left, as a field for a tool of radius `r`.
    fn sure_box(&self, r: f64) -> Option<Dexel> {
        let b = crate::setup_align::bounds(self.standing.iter().copied())?;
        covering(&crate::geometry::cube(b.min, b.max).facets, r).ok()
    }

    /// Each place over each block of `beside`, and a place on such a block over the first one. The highest stock of all copies is read, or
    /// the uncut one, so this can clear them and cannot hold them.
    fn clear_of_the_blocks(&self, places: &[V], beside: &[V]) -> bool {
        let on_its_own = |p: &V| beside.contains(p);
        if beside.is_empty() {
            return true;
        }
        if places.iter().any(on_its_own) && self.whole().own_block() != Found::Clear {
            return false;
        }
        let bases = || std::iter::once(&[0.0; 3]).chain(beside);
        places.iter().flat_map(|p| bases().map(move |b| (p, b))).all(|(p, b)| {
            let path = shifted(self.path, [p[0] - b[0], p[1] - b[1], p[2] - b[2]]);
            let there = Job { path: &path, ..self.whole() };
            // The stock of the setup before stands beside each copy. A place on the first plate was read in it.
            let past = self.standing.is_empty() || !on_its_own(p) && *b == [0.0; 3] || matches!(there.read(false, |r| there.sure_box(r).is_some_and(|dex| there.surely(&dex)), |_| Ok(None)), Ok(Some(Seen::Clear)));
            let read = p == b || !on_its_own(p) && *b == [0.0; 3];
            past && (read || matches!(there.uncut(), Ok(Some(Seen::Clear))))
        })
    }

    /// The path over the grid that `grid` makes for a tool radius: finer and finer until the answer is sure.
    ///
    /// `sure`: is the nose surely clear at this radius? The grid itself says it never: a fin between the centres of two cells is not in it.
    /// `turned`: a turn between two setups can lay more on the cells than there is, so a centre in the nose is no sure hit.
    fn read(&self, turned: bool, sure: impl Fn(f64) -> bool, grid: impl Fn(f64) -> Result<Option<Dexel>, String>) -> Result<Option<Seen>, String> {
        let mut last: Option<(Seen, f64)> = None;
        for k in 0..=HALVINGS {
            let r = self.radius * 0.5_f64.powi(k);
            if sure(r) {
                return Ok(Some(Seen::Clear));
            }
            let Some(dex) = grid(r)? else { return Ok(None) };
            if last.is_some_and(|(_, cell)| dex.cell > 0.99 * cell) {
                break;
            }
            let seen = match self.nose.read(self.path, self.own_cut.as_ref(), &dex).ok_or(NO_NUMBER)? {
                NoseRead::Clear => Seen::Unsure,
                NoseRead::Near(hit) => Seen::Hit(hit, true),
                NoseRead::Meets(hit) => Seen::Hit(hit, false),
            };
            last = Some((seen, dex.cell));
            if dex.cell <= FINE || (!turned && matches!(seen, Seen::Hit(_, false))) {
                break;
            }
        }
        Ok(last.map(|(seen, _)| seen))
    }

    fn surely(&self, dex: &Dexel) -> bool {
        self.nose.surely_clear(self.path, self.own_cut.as_ref(), dex)
    }

    /// The uncut block.
    fn uncut(&self) -> Result<Option<Seen>, String> {
        let sure = |r| covering(self.own, r).is_ok_and(|dex| self.surely(&dex));
        self.read(false, sure, |r| mesh_grid(self.own, r).map(Some))
    }

    /// Is the nose surely clear of the block less what the cuts ahead surely took?
    fn sure_after_the_cuts(&self, r: f64) -> bool {
        let less = covering(self.own, r).and_then(|dex| crate::rest::less_the_sure_cuts(self.world, self.op_name, self.setup, dex));
        if less.is_ok_and(|dex| self.surely_with_copies(dex)) {
            return true;
        }
        // A cut that not each copy of a folder has in the same way is only in the grid of the copies. That one starts on the centres
        // of the cells, which are the whole of a box and of no other shape.
        let copies = is_box(self.own) && !crate::rest::same_as_alone(self.world, self.op_name, self.setup);
        let plan = || crate::rest::posted_plan(self.world, self.op_name, self.setup, r).ok().flatten();
        copies && plan().and_then(|plan| plan.simulate_sure().ok()).is_some_and(|dex| self.surely(&dex))
    }
}

/// How many of `places` are read over the stock that stands there, in the order of the program: a strike that each copy has is in the
/// first one, which is read in each case.
fn read_in_full(places: usize, moves: usize) -> usize {
    (MOST_WORK / places.saturating_mul(moves).max(1)).clamp(1, places.max(1))
}

/// `path` moved by `d`.
fn shifted(path: &Toolpath, d: V) -> Toolpath {
    let mut there = path.clone();
    for m in &mut there.moves {
        (m.from, m.to) = (moved(m.from, d), moved(m.to, d));
        if let Some(arc) = &mut m.arc {
            let (u, v) = match arc.plane {
                ArcPlane::Xy => (d[0], d[1]),
                ArcPlane::Xz => (d[0], d[2]),
                ArcPlane::Yz => (d[1], d[2]),
            };
            (arc.center.x, arc.center.y) = (arc.center.x + u, arc.center.y + v);
        }
    }
    there
}

fn said(seen: Seen) -> Found {
    match seen {
        Seen::Clear => Found::Clear,
        Seen::Unsure => Found::Unread(THIN.into()),
        Seen::Hit(hit, near) => Found::Hold(hit, near),
    }
}

#[cfg(test)]
mod tests {
    use super::read_in_full;

    /// Each place where the work is small, else the first ones, and never none.
    #[test]
    fn the_first_places_are_read_until_the_work_is_done() {
        for (places, moves, read) in [(1, 9_000_000, 1), (25, 2_600, 25), (36, 1_543, 36), (36, 2_600, 21), (16, 10_000, 12), (10_000, 10_000, 1), (0, 0, 1)] {
            assert_eq!(read_in_full(places, moves), read, "{places} places of {moves} moves");
        }
    }
}

//! The highest stock of all copies of an operation in a pattern folder (#9212): the grid of what cuts them all, lowered to the
//! highest grid of the rest of the program ahead as each copy sees it. That second grid is the same for each operation of the
//! folder, so it is kept.
//! Provenance: our own design notes (what one copy has uncut stands for all of them).

use std::hash::Hasher;

use flecs_ecs::prelude::World;

use super::across::{Bounds, Chain, carried_body, round_rim::cut_side};
use super::copies::{Seen, V, reach};
use super::plate::{Plate, Rect};
use super::stock_state::{self, Keyed, Source};
use super::{PriorPlan, atoms, nose_tips, setup_sure, sweep};
use crate::cl::Move;
use crate::stock_sim::{self, Columns, Dexel, SimOp, TiltRead, carry::Held};

/// The most cells of drilled holes that are read from the exact record.
const MOST_CELLS: usize = 200_000;
/// Float noise of a place (mm).
const SAME: f64 = 1e-6;

/// The three readings of a program ahead: what stands, what surely stands, and that over the block which enters the setup.
#[derive(Clone, Copy)]
pub(super) enum Reading {
    Left,
    Sure,
    SetupSure,
}

/// Where the grids of the copies are kept, one for each [`Reading`].
pub(super) fn kept(world: &World, setup: Option<&str>, min_r: f64, seen: &[Seen], at: &[V]) -> Vec<Keyed> {
    let key = |reading: u8| {
        let mut h = std::hash::DefaultHasher::new();
        h.write(b"camcraft-pattern-copies-grid-9212");
        h.write_u8(reading);
        h.write(format!("{:?}", stock_sim::carry_engine()).as_bytes());
        h.write_u64(min_r.to_bits());
        crate::operation::write_setup_stock(world, setup, &mut h)?;
        at.iter().flatten().for_each(|v| h.write_u64(v.to_bits()));
        for (chain, plate) in seen {
            crate::operation::write_setup_stock(world, chain.origin(), &mut h)?;
            h.write_u8(u8::from(plate.is_some()));
            plate.iter().flat_map(Plate::numbers).for_each(|v| h.write_u64(v.to_bits()));
            for s in &chain.segments {
                h.write(format!("{:?}", s.turn).as_bytes());
                h.write_u64(stock_state::key_of(&s.ops));
            }
        }
        Some(h.finish())
    };
    (0..3).map_while(key).map(|k| stock_state::keyed(world, k)).collect()
}

impl PriorPlan {
    /// The grid of `reading` for one place, or the highest one of all copies of a pattern folder.
    ///
    /// # Errors
    /// The first refusal of a grid.
    pub(super) fn at_each_copy(&self, reading: Reading) -> Result<Dexel, String> {
        let mut all = self.read(reading)?;
        if self.copies.is_empty() {
            return Ok(all);
        }
        let highest = || {
            let mut highest: Option<Dexel> = None;
            for copy in &self.copies {
                camcraft_motion::cancel::check_inner().map_err(|e| e.to_string())?;
                let dex = on_plate(copy.read(reading)?, copy.plate.as_ref())?;
                match &mut highest {
                    Some(all) => all.raise_to(&dex)?,
                    None => highest = Some(dex),
                }
            }
            highest.ok_or_else(|| "a pattern folder has no copy".to_owned())
        };
        let seen = match self.kept.get(reading as usize) {
            Some(kept) => kept.get_or(highest)?,
            None => highest()?,
        };
        all.lower_to(&seen)?;
        Ok(all)
    }

    /// The world grid of a pattern folder (#9850 review 6567953595
    /// BLOCKER 2): the stock with every cutting operation at the places
    /// it cuts, in the world frame - never a copy's frame, never a
    /// disabled Copy 1's cut, which posts no rapid and clears no enabled
    /// place. The R plane law's per-place read asks each enabled place
    /// its own question at the operation's own place against this one
    /// grid: the world frame answers every place's read at its own
    /// offset, where the merge above answers the folder's. `None` for an
    /// operation in no folder, for a carried chain, and where the work is
    /// too much - the law then reads no per-place grid, and a copy that
    /// stands off refuses. The grid is read whole - no plate keeps its
    /// columns: the per-place read judges holes anywhere in the stock.
    ///
    /// # Errors
    /// The first refusal of the grid.
    pub(crate) fn place_grids(&self) -> Result<Option<Dexel>, String> {
        match &self.world {
            Some(plan) => {
                camcraft_motion::cancel::check_inner().map_err(|e| e.to_string())?;
                plan.read(Reading::Left).map(Some)
            }
            None => Ok(None),
        }
    }

    fn read(&self, reading: Reading) -> Result<Dexel, String> {
        match reading {
            Reading::Left if self.in_folder && !self.carried.is_empty() => self.opened(),
            Reading::Left => self.left(),
            Reading::Sure => self.sure(),
            Reading::SetupSure => self.setup_sure(),
        }
    }

    /// The plan without each operation that cuts nothing under a height which the others prove for the whole block: a Face
    /// over a plate is one number then, and no sweep of each of its rows for each copy.
    pub(super) fn proved(mut self) -> Self {
        let Some(box_xy) = self.box_xy.filter(|_| self.carried.is_empty()) else { return self };
        let Source::Batch(held) = &self.source else { return self };
        let Held::Plain(stock_sim::Stock::Column(block)) = held.as_ref() else { return self };
        let tips = nose_tips(&self.ahead);
        let ops: Vec<SimOp> = atoms(&self.ahead, &tips).into_iter().filter(|(_, drill)| !*drill).map(|(op, _)| op).collect();
        self.top = stock_sim::sure_box_top(&ops, box_xy, block.stock_z);
        if let Some(top) = self.top {
            self.ahead.retain(|a| a.nose.is_some() || lowest(&a.moves) < top);
        }
        self
    }

    /// The stock with the holes of the earlier setups open. After a turn a column that is cut through from its other side reads
    /// its standing top. The exact record knows the hole, but the grids of the copies are laid over each other, and no record
    /// goes with them. So each column that is cut through, with the ones around it, is written as air, and at the rim of such an
    /// opening and in the reach of a drill each one that the record reads lower.
    fn opened(&self) -> Result<Dexel, String> {
        let Source::Batch(held) = &self.source else { return self.left() };
        if self.over.is_some() || self.fills_a_gap()? {
            return self.left(); // the declared material hides what an earlier setup opened, as for one place
        }
        let mut held = held.as_ref().clone();
        sweep(&mut held, &self.ahead)?;
        for (turn, ops) in &self.carried {
            held = match held {
                Held::Carried(c) => Held::Carried(c.carry_read(turn, TiltRead::Covering)?),
                Held::Plain(_) => return Err("a plain prior stock cannot be carried between setups".into()),
            };
            sweep(&mut held, ops)?;
        }
        let body = match held {
            Held::Carried(c) => c.into_body()?,
            held @ Held::Plain(_) => return held.into_tops(),
        };
        let (nx, ny) = (body.dex.nx, body.dex.ny);
        let empty: Vec<bool> = (0..nx * ny).map(|k| body.empty_at(k)).collect();
        let free = |ix: usize, iy: usize| {
            (iy.saturating_sub(1)..=(iy + 1).min(ny.saturating_sub(1))).all(|y| (ix.saturating_sub(1)..=(ix + 1).min(nx.saturating_sub(1))).all(|x| empty[y * nx + x]))
        };
        let (inside, rim): (Vec<usize>, Vec<usize>) = (0..nx * ny).filter(|k| empty[*k]).partition(|k| free(k % nx, k / nx));
        let mut dex = body.dex;
        let mut open: Vec<(usize, f64)> = inside.into_iter().map(|k| (k, f64::NEG_INFINITY)).collect();
        open.extend(self.recorded(&dex, &rim));
        open.into_iter().for_each(|(k, z)| dex.set(k, z));
        Ok(dex)
    }

    /// The setup declares material where the carried stock has none (#9139): that material is not cut by an earlier setup, and
    /// its grid has no exact record.
    fn fills_a_gap(&self) -> Result<bool, String> {
        let (Some(past), Source::Batch(held)) = (&self.past, &self.source) else { return Ok(false) };
        past.fills(&setup_sure::box_on_lattice(held.as_ref().clone(), self.carried.iter().map(|(t, _)| t), 0.0)?)
    }

    /// The columns of `rim`, and the ones in the reach of a drill of an earlier setup, that the exact record of `dex` reads lower
    /// than they stand.
    fn recorded(&self, dex: &Dexel, rim: &[usize]) -> Vec<(usize, f64)> {
        let turns: Vec<_> = self.carried.iter().map(|(t, _)| *t).collect();
        let earlier = std::iter::once(&self.ahead).chain(self.carried.iter().map(|(_, ops)| ops)).zip(0..turns.len());
        let holes: Vec<[f64; 4]> = earlier.flat_map(|(ops, i)| ops.iter().filter(|a| a.drill).filter_map(|a| reach(a, &turns[i..])).collect::<Vec<_>>()).collect();
        let r = dex.cell * std::f64::consts::FRAC_1_SQRT_2;
        let cols = Columns::of_grid(dex);
        let at = |k: usize| (k, dex.center(k % dex.nx, k / dex.nx));
        let drilled = (0..dex.nx * dex.ny).map(at).filter(|(_, q)| holes.iter().any(|h| q.x > h[0] && q.x < h[1] && q.y > h[2] && q.y < h[3]));
        drilled
            .chain(rim.iter().copied().map(at))
            .take(MOST_CELLS)
            .filter_map(|(k, q)| crate::verify::prior_material_top(&cols, q, r, 1e-6).filter(|z| *z < dex.top_at(k)).map(|z| (k, z)))
            .collect()
    }
}

/// The lowest place of the tip on these moves; `-inf` for an arc that can go under its ends.
fn lowest(moves: &[Move]) -> f64 {
    moves.iter().map(|m| if m.arc.as_ref().is_none_or(|a| a.plane.is_xy()) { m.from.z.min(m.to.z) } else { f64::NEG_INFINITY }).fold(f64::INFINITY, f64::min)
}

/// `dex` without what stands past the edge of the plate of its copy, where no block of another copy stands (#9270).
fn on_plate(dex: Dexel, plate: Option<&Plate>) -> Result<Dexel, String> {
    let boxes = plate.map(|p| inside(p, dex.cell)).unwrap_or_default();
    let part = |mut dex: Dexel, [x0, x1, y0, y1]: Rect| {
        dex.keep_columns(|x| x > x0 && x < x1, |y| y > y0 && y < y1);
        dex
    };
    match boxes[..] {
        [] => Ok(dex),
        [one] => Ok(part(dex, one)),
        [first, ref beside @ ..] => beside.iter().try_fold(part(dex.clone(), first), |mut all, b| {
            all.raise_to(&part(dex.clone(), *b))?;
            Ok(all)
        }),
    }
}

/// Where the centre of a cell stands that a part of the plate reaches.
fn inside(plate: &Plate, cell: f64) -> Vec<Rect> {
    let h = 0.5 * cell + SAME;
    plate.parts().iter().map(|&[x0, x1, y0, y1]| [x0 - h, x1 + h, y0 - h, y1 + h]).collect()
}

/// The body that enters the setup as each copy has it, on one lattice, and the least radius that sets the lattice; none when no setup is crossed.
/// Between them: the box that holds its metal, where a side can be a cut face (#9365). The grid has no exact record, but each body has one.
pub(super) fn body_of_copies(world: &World, common: &Chain, seen: &[Seen], tool_r: f64, read: TiltRead) -> Result<Option<(Dexel, Option<Bounds>, f64)>, String> {
    if !common.crosses() {
        return Ok(None);
    }
    let min_r = seen.iter().map(|(chain, _)| chain).chain([common]).flat_map(Chain::ops).filter(|a| a.cut).map(|a| a.radius).filter(|r| *r > 0.0).fold(tool_r, f64::min);
    let cut = seen.iter().map(|(chain, _)| chain).chain([common]).any(cut_side::applies);
    let (mut all, mut copies): (Option<Dexel>, Option<Bounds>) = (None, None);
    for (chain, plate) in seen {
        let there = carried_body(world, chain, min_r, false, read)?;
        if cut {
            let held = cut_side::held(&there);
            copies = Some(copies.map_or(held, |c| cut_side::both(c, held)));
        }
        let dex = on_plate(there.dex.clone(), plate.as_ref())?;
        match &mut all {
            Some(all) => all.raise_to(&dex)?,
            None => all = Some(dex),
        }
    }
    let first = carried_body(world, common, min_r, false, read)?;
    let held = cut.then(|| cut_side::held(&first)).map(|h| copies.map_or(h, |c| cut_side::shared(h, c)));
    let mut body = first.dex.clone();
    all.iter().try_for_each(|all| body.lower_to(all))?;
    Ok(Some((body, held, min_r)))
}

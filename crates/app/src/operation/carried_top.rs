//! #9330: the stock that a setup takes from the one before it, as the law of a
//! first rapid on a top reads it ([`super::on_standing_top`]). Two readings: the
//! uncut block, which is cheap and never too low, and the body that the cuts
//! left, which is read only where the block gives a finding.
//!
//! The body is a grid that is read at the middle of each cell. After a tilted
//! turn, and where the uncut stock has a slope or a round side up, the real stock
//! stands over that reading. The uncut block is then the only one that is judged.
//! After a quarter turn the top can be a corner between two walls that a cut left,
//! so the top and the bottom of the uncut block stay.
//!
//! The declared stock of the setup is not in it: a start on the setup's own
//! block is the choice of the user.
//!
//! Provenance: our own design over our own rest chain; no vendor material
//! consulted.

use flecs_ecs::prelude::World;

use crate::geometry::{Point3, transform_point};
use crate::stock::StockShape;
use crate::stock_sim::{CarryTurn, TiltRead};

/// An axis-aligned box, `(min, max)`.
type Bounds = (Point3, Point3);

/// The operation that asks, and the radius of its tool.
pub(super) struct Carried<'a> {
    pub world: &'a World,
    pub op_name: &'a str,
    pub setup: Option<&'a str>,
    pub tool_r: f64,
}

/// The uncut stock that a setup is entered with.
pub(super) enum Uncut {
    /// Nothing is carried in.
    Nothing,
    /// The block of the rest chain. The cuts ahead can have made it lower.
    Block(Bounds),
    /// Blocks that are judged as they are: no cut of the program ahead touched
    /// them, or the body that the cuts left can read lower than it is.
    Whole(Vec<Point3>),
}

impl Uncut {
    /// The points that no point of the stock is higher than, along any axis.
    pub(super) fn corners(&self) -> Vec<Point3> {
        match self {
            Uncut::Nothing => Vec::new(),
            Uncut::Block(b) => corners_of(*b),
            Uncut::Whole(points) => points.clone(),
        }
    }
}

impl Carried<'_> {
    pub(super) fn uncut(&self) -> Uncut {
        match crate::rest::carried_stock_block(self.world, self.op_name, self.setup) {
            Ok(Some((origin, block))) if self.reads_low(&origin) => Uncut::Whole(corners_of(block)),
            Ok(Some((_, block))) => Uncut::Block(block),
            // The rest chain does not stop in a setup that only a probe runs in,
            // and a refused carry has no block: the blocks as they stand.
            _ => {
                let points = super::standing_top::carried_uncut(self.world, self.op_name, self.setup);
                if points.is_empty() { Uncut::Nothing } else { Uncut::Whole(points) }
            }
        }
    }

    /// Can the body be lower than the stock that really comes in? `origin` is the
    /// setup whose block it is cut from. A flat top is read as it is; an edge or a
    /// round side that slants over a cell is not.
    fn reads_low(&self, origin: &str) -> bool {
        let Ok(turns) = crate::rest::carried_turns(self.world, self.op_name, self.setup) else { return true };
        if turns.iter().any(|t| matches!(t, CarryTurn::Tilted(_))) {
            return true;
        }
        let stays_up = turns.iter().all(|t| !t.re_read());
        super::standing_top::upright_box(self.world, origin).is_none() && !(stays_up && is_upright_round(self.world, origin))
    }

    /// Does the body take a turn after which its columns are read again? Its top
    /// and its bottom are then sides that a cut of an earlier setup can have made,
    /// and a corner between two of them stands between two rays.
    fn is_on_its_side(&self) -> bool {
        crate::rest::carried_turns(self.world, self.op_name, self.setup).map_or(true, |turns| turns.iter().any(CarryTurn::re_read))
    }

    /// The corners of the stock that really comes in. A body that cannot be
    /// read keeps its uncut block: too much stock is the safe side.
    pub(super) fn left(&self, uncut: &Uncut) -> Vec<Point3> {
        let Uncut::Block(block) = uncut else { return uncut.corners() };
        match crate::rest::carried_stock_body(self.world, self.op_name, self.setup, self.tool_r, *block, TiltRead::Covering) {
            Ok(body) => body.map_or_else(Vec::new, |(mut bounds, dex)| {
                if self.is_on_its_side() {
                    (bounds.0.z, bounds.1.z) = (block.0.z, block.1.z);
                }
                // The box can end at the cut face already (#9365): the half cell counts from the cells.
                let cells = crate::rest::bounds_in(&dex, *block).unwrap_or(bounds);
                corners_of(with_sides(bounds, cells, dex.cell * 0.5, *block))
            }),
            Err(e) => {
                tracing::warn!(op = %self.op_name, "the carried body is unreadable, its uncut block is judged: {e}");
                uncut.corners()
            }
        }
    }
}

/// Is the stock of `setup` a round bar that stands on its end? Its top is flat.
fn is_upright_round(world: &World, setup: &str) -> bool {
    let Some(e) = crate::setup::stock_entity(world, Some(setup)) else { return false };
    if !matches!(crate::model::stock_def_of(world, &e), Some(StockShape::Cylinder { .. })) {
        return false;
    }
    let rot = crate::model::transform_of(world, &e).unwrap_or_default().rot;
    let up = transform_point(Point3::new(0.0, 0.0, 1.0), Point3::new(0.0, 0.0, 0.0), rot);
    up.z.abs() >= 1.0 - 1e-12
}

/// `bounds` with its four sides moved out to `by` half a cell past `cells`, the box
/// of the cells, inside `block`. A wall that a cut left can stand anywhere between
/// the last cell centre that holds stock and the next one, so up to half a cell past
/// that box. A rotary kind reads the sides, and after a quarter turn a side can be a
/// face that a cut left. No side moves in, and the top is not moved.
fn with_sides((lo, hi): Bounds, (c0, c1): Bounds, by: f64, (b0, b1): Bounds) -> Bounds {
    (
        Point3::new(lo.x.min(c0.x - by).max(b0.x), lo.y.min(c0.y - by).max(b0.y), lo.z),
        Point3::new(hi.x.max(c1.x + by).min(b1.x), hi.y.max(c1.y + by).min(b1.y), hi.z),
    )
}

fn corners_of((lo, hi): Bounds) -> Vec<Point3> {
    (0..8).map(|i| Point3::new([lo.x, hi.x][i & 1], [lo.y, hi.y][(i >> 1) & 1], [lo.z, hi.z][i >> 2])).collect()
}

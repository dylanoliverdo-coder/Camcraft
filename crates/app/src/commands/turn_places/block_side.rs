//! The block under a page whose Source is a stock. No part is the one part in it, so
//! a place can lie on the side of the block, which stays when a body in it moves.
//! Provenance: our own stock law, and plain point to segment distance.

use flecs_ecs::prelude::World;

use super::bodies::{Part, picked, stock_at};
use crate::geo2d::{Point2, point_segment_distance};
use crate::geometry::{Point3, Triangle, transform_point};
use crate::operation::{SrcRef, stock_facets};
use crate::schema::{Location, Operation};
use crate::setup_align::alignment;

/// The facets of each stock that the source names, in the setup. Empty: it cannot be
/// read, and then nothing says what lies on it. And how the setup holds the part: a
/// half turn of the setup leaves a box as it was, and the block still turned.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Block(Vec<Vec<Triangle>>, Option<Location>);

impl Block {
    pub(super) fn of(world: &World, op: &Operation, part: &Part) -> Self {
        let stocks = match &op.src {
            // The places in a stock belong to the one part in it.
            _ if matches!(part, Part::One(_)) => Vec::new(),
            SrcRef::Stock => vec![SrcRef::Stock],
            _ => picked(op).into_iter().filter(|n| stock_at(world, n).is_some()).map(SrcRef::Entity).collect(),
        };
        Self(stocks.iter().map(|src| stock_facets(world, op.setup.as_deref(), src).unwrap_or_default()).collect(), alignment(world, op.setup.as_deref()))
    }

    /// Whether the point is as near to the side of a block, seen from above. A block
    /// that has no upright side can be near to each point.
    pub(super) fn near(&self, p: Point2, reach: f64) -> bool {
        self.0.iter().any(|facets| {
            let at = |q: Point3| Point2::new(q.x, q.y);
            let sides = facets.iter().map(|t| [at(t.a), at(t.b), at(t.c)])
                .filter(|[a, b, c]| ((b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x)).abs() <= 1e-6);
            let gap = sides.flat_map(|[a, b, c]| [(a, b), (b, c), (c, a)]).map(|(a, b)| point_segment_distance(p, a, b)).reduce(f64::min);
            gap.is_none_or(|gap| gap <= reach)
        })
    }

    /// Whether the blocks made this move too: corner by corner, or after a turn of the
    /// setup the same corners in any order (the block is fitted again then). Without a
    /// block, yes.
    pub(super) fn went(&self, now: &Self, step: Location) -> bool {
        let near = |a: &Point3, b: &Point3| (a.x - b.x).hypot(a.y - b.y).hypot(a.z - b.z) <= 1e-6;
        self.known() && self.0.len() == now.0.len() && self.0.iter().zip(&now.0).all(|(old, new)| {
            let there: Vec<_> = corners(old).map(|p| transform_point(p, step.pos, step.rot)).collect();
            let new: Vec<_> = corners(new).collect();
            if there.len() == new.len() && there.iter().zip(&new).all(|(a, b)| near(a, b)) {
                return true;
            }
            // A cast shape with many facets is not fitted again.
            self.1 != now.1 && there.len() * new.len() <= 1_000_000 && there.iter().all(|a| new.iter().any(|b| near(a, b))) && new.iter().all(|b| there.iter().any(|a| near(a, b)))
        })
    }

    pub(super) fn known(&self) -> bool {
        self.0.iter().all(|facets| !facets.is_empty())
    }
}

fn corners(facets: &[Triangle]) -> impl Iterator<Item = Point3> + '_ {
    facets.iter().flat_map(|t| [t.a, t.b, t.c])
}

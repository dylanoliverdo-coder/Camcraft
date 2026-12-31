//! What the places of a page stand on: the outlines and the edges of a source,
//! by their geometry alone. A new version of a body, or an edit of a drawing,
//! leaves a place alone when the outline nearest to it is the same one.
//! Provenance: our own content ids of edge chains, and plain point to polyline
//! distance.

use std::hash::{Hash, Hasher};
use std::sync::Arc;

use flecs_ecs::prelude::World;

use super::bodies::{Stocks, can_cut};
use super::lays::Lays;
use crate::geo2d::{Point2, point_segment_distance};
use crate::geometry::feature::{self, Features};
use crate::geometry::sketch_chains::{ChainSegment, sample_segments};
use crate::geometry::sketch_data::SketchData;
use crate::geometry::{Point3, Triangle, transform_point};
use crate::schema::Operation;
use crate::{model, sketch};

#[derive(Clone, Debug)]
enum Shape {
    /// The digest of the features tells two bodies apart at no cost.
    Body(Option<u64>, Arc<Features>, Arc<[Triangle]>),
    Drawing(Arc<SketchData>),
}

/// The bodies and the drawings that the source of an operation names.
#[derive(Clone, Debug)]
pub(super) struct Ground(Vec<(String, Shape)>);

/// The body of an outline, its hash and its line.
type Outline<'a> = (&'a str, u64, Vec<Point2>);

/// How far a place on an outline can lie beside it, mm.
pub(super) const ON: f64 = 0.02;

impl Ground {
    pub(super) fn of(world: &World, op: &Operation) -> Self {
        let shape = |name: &String| {
            let e = model::find_by_name(world, name)?;
            if let Some(sketch) = sketch::sketch_of(world, &e) {
                return Some(Shape::Drawing(sketch.data));
            }
            Some(Shape::Body(model::geometry_signature(world, &e), model::features_of(world, &e)?, model::facets_of(world, &e)?))
        };
        Self(can_cut(world, op, Stocks::Own).into_iter().filter_map(|n| shape(&n).map(|s| (n, s))).collect())
    }

    /// Whether a body or a drawing that is in both has other outlines.
    pub(super) fn differs(&self, now: &Self) -> bool {
        self.0.iter().any(|(name, old)| now.0.iter().any(|(n, new)| n == name && match (old, new) {
            (Shape::Body(a, ..), Shape::Body(b, ..)) => a != b,
            (Shape::Drawing(a), Shape::Drawing(b)) => !Arc::ptr_eq(a, b) && ids(a) != ids(b),
            _ => true,
        }))
    }

    /// Whether the outline nearest to each point is the same one in both. The
    /// points and the bodies lie as `lays` says.
    pub(super) fn holds(&self, now: &Self, lays: &Lays, points: &[Point2]) -> bool {
        let (old, new) = (self.outlines(lays), now.outlines(lays));
        points.iter().all(|p| {
            let near = nearest(&old, *p, |(_, id, _)| *id);
            !near.is_empty() && near == nearest(&new, *p, |(_, id, _)| *id)
        })
    }

    /// The bodies on which a point lies: those with an outline there. Else the one
    /// of the nearest outline, or two at the same distance, with each body that is
    /// round the point: where one body lies on another, both.
    pub(super) fn under(&self, lays: &Lays, p: Point2) -> Vec<&str> {
        let gaps: Vec<_> = self.outlines(lays).into_iter().map(|(name, _, line)| (gap(&line, p), name)).collect();
        let least = gaps.iter().map(|(d, _)| *d).fold(f64::INFINITY, f64::min);
        let mut at: Vec<_> = gaps.into_iter().filter(|(d, _)| *d <= least.max(0.0) + ON).map(|(_, name)| name).collect();
        if least > ON {
            at.extend(self.round(lays, p));
        }
        at.sort_unstable();
        at.dedup();
        at
    }

    /// Whether the point is inside a body or a drawing, or as near to an outline.
    pub(super) fn takes(&self, lays: &Lays, p: Point2, reach: f64) -> bool {
        self.outlines(lays).iter().any(|(.., line)| gap(line, p) <= reach) || !self.round(lays, p).is_empty()
    }

    /// The bodies whose facets cover the point, and the drawings with a closed
    /// outline round it, seen from above.
    fn round(&self, lays: &Lays, p: Point2) -> Vec<&str> {
        self.0.iter().filter(|(name, shape)| match shape {
            Shape::Body(_, _, facets) => lays.get(name).and_then(|l| l.upright).is_some_and(|pose| facets.iter().any(|t| {
                let [a, b, c] = [t.a, t.b, t.c].map(|q| transform_point(q, pose.pos, pose.rot));
                let side = |a: Point3, b: Point3| (b.x - a.x) * (p.y - a.y) - (b.y - a.y) * (p.x - a.x);
                let sides = [side(a, b), side(b, c), side(c, a)];
                sides.iter().any(|s| *s != 0.0) && (sides.iter().all(|s| *s >= 0.0) || sides.iter().all(|s| *s <= 0.0))
            })),
            Shape::Drawing(_) => self.outlines(lays).iter().any(|(n, _, line)| *n == name.as_str() && inside(line, p)),
        }).map(|(name, _)| name.as_str()).collect()
    }

    fn outlines(&self, lays: &Lays) -> Vec<Outline<'_>> {
        self.0.iter().filter_map(|(name, shape)| Some((name.as_str(), shape, lays.get(name)?.upright?))).flat_map(|(name, shape, pose)| {
            let at = |x: f64, y: f64, z: f64| {
                let p = transform_point(Point3::new(x, y, z), pose.pos, pose.rot);
                Point2::new(p.x, p.y)
            };
            match shape {
                Shape::Body(_, f, _) => feature::chains(f).iter()
                    .map(|c| (name, hashed(&c.id), feature::chain_points(f, c).iter().map(|p| at(p[0], p[1], p[2])).collect())).collect::<Vec<_>>(),
                Shape::Drawing(d) => loops(d).map(|(segments, closed)| {
                    let line = sample_segments(segments, closed, 0.01);
                    let back = line.first().filter(|_| closed);
                    (name, outline_id(segments), line.iter().chain(back).map(|p| at(p.x, p.y, 0.0)).collect())
                }).collect(),
            }
        }).collect()
    }
}

fn loops(data: &SketchData) -> impl Iterator<Item = (&[ChainSegment], bool)> {
    let chains = data.chains();
    chains.closed.iter().map(|c| (c.segments.as_slice(), true)).chain(chains.open.iter().map(|c| (c.segments.as_slice(), false)))
}

/// An outline by its curves: not by its layer, which the id of a chain names.
fn outline_id(segments: &[ChainSegment]) -> u64 {
    hashed(&segments.iter().map(|s| format!("{:?}", s.curve)).collect::<Vec<_>>())
}

fn ids(data: &SketchData) -> Vec<u64> {
    let mut all: Vec<u64> = loops(data).map(|(segments, _)| outline_id(segments)).collect();
    all.sort_unstable();
    all
}

fn hashed(of: &impl Hash) -> u64 {
    let mut h = std::hash::DefaultHasher::new();
    of.hash(&mut h);
    h.finish()
}

/// Even and odd crossings of a line that comes back to its start.
fn inside(line: &[Point2], p: Point2) -> bool {
    let closed = line.first().zip(line.last()).is_some_and(|(a, b)| line.len() > 3 && (a.x - b.x).hypot(a.y - b.y) <= 1e-7);
    closed && line.windows(2).filter(|w| (w[0].y > p.y) != (w[1].y > p.y) && p.x < w[0].x + (p.y - w[0].y) * (w[1].x - w[0].x) / (w[1].y - w[0].y)).count() % 2 == 1
}

fn gap(line: &[Point2], p: Point2) -> f64 {
    line.windows(2).map(|w| point_segment_distance(p, w[0], w[1])).fold(f64::INFINITY, f64::min)
}

/// The outlines at the least distance: an upper and a lower edge can be equal.
fn nearest<'a, T: Ord>(all: &[Outline<'a>], p: Point2, what: impl Fn(&Outline<'a>) -> T) -> Vec<T> {
    let gaps: Vec<_> = all.iter().map(|o| (gap(&o.2, p), what(o))).collect();
    let least = gaps.iter().map(|(d, _)| *d).fold(f64::INFINITY, f64::min);
    let mut at: Vec<T> = gaps.into_iter().filter(|(d, _)| *d <= least + 1e-6).map(|(_, id)| id).collect();
    at.sort_unstable();
    at.dedup();
    at
}

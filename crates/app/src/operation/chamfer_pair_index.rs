//! Private integer-box index for the sketch Chamfer pair law.
//! Boxes are inclusive; only a strict gap prunes a subtree.

use crate::geo2d::{Point2, Region, SCALE};
use super::{Kind, work};
use super::exact::{self, Boundary, GridBox, GridEdge, GridPoint};

struct Node { bounds: GridBox, children: Option<(usize, usize)>, edge: usize }

pub(in crate::operation::chamfer_sketch) struct Prepared {
    rings: Vec<Vec<GridPoint>>,
    edges: Vec<GridEdge>,
    nodes: Vec<Node>,
    root: Option<usize>,
    #[cfg(test)]
    brute: bool,
}

fn edge_box(a: GridPoint, b: GridPoint) -> GridBox {
    GridBox { min: GridPoint { x: a.x.min(b.x), y: a.y.min(b.y) },
        max: GridPoint { x: a.x.max(b.x), y: a.y.max(b.y) } }
}

fn union(a: GridBox, b: GridBox) -> GridBox {
    GridBox { min: GridPoint { x: a.min.x.min(b.min.x), y: a.min.y.min(b.min.y) },
        max: GridPoint { x: a.max.x.max(b.max.x), y: a.max.y.max(b.max.y) } }
}

fn intersects(a: GridBox, b: GridBox) -> bool {
    a.min.x <= b.max.x && b.min.x <= a.max.x && a.min.y <= b.max.y && b.min.y <= a.max.y
}

impl Prepared {
    pub(in crate::operation::chamfer_sketch) fn new(region: &Region) -> Result<Self, ()> {
        let mut this = Self { rings: Vec::new(), edges: Vec::new(),
            nodes: Vec::new(), root: None,
            #[cfg(test)] brute: false };
        for points in region.loops() {
            let grid = points.points().iter().copied().map(|p| {
                work(Kind::Build);
                exact::grid(p)
            }).collect::<Result<Vec<_>, _>>()?;
            exact::winding(&grid)?;
            for (i, &a) in grid.iter().enumerate() {
                work(Kind::Build);
                this.edges.push(GridEdge { a, b: grid[(i + 1) % grid.len()] });
            }
            this.rings.push(grid);
        }
        let mut ids = (0..this.edges.len()).inspect(|_| work(Kind::Build)).collect::<Vec<_>>();
        if !ids.is_empty() { this.root = Some(this.build(&mut ids)); }
        Ok(this)
    }

    fn build(&mut self, ids: &mut [usize]) -> usize {
        let first = &self.edges[ids[0]];
        let mut bounds = edge_box(first.a, first.b);
        for &id in &ids[1..] {
            work(Kind::Build);
            let edge = &self.edges[id];
            bounds = union(bounds, edge_box(edge.a, edge.b));
        }
        let children = if ids.len() == 1 { None } else {
            let x = bounds.max.x - bounds.min.x >= bounds.max.y - bounds.min.y;
            let middle = ids.len() / 2;
            ids.select_nth_unstable_by_key(middle, |&id| {
                work(Kind::Build);
                let edge = &self.edges[id];
                if x { edge.a.x + edge.b.x } else { edge.a.y + edge.b.y }
            });
            let (left, right) = ids.split_at_mut(middle);
            Some((self.build(left), self.build(right)))
        };
        let id = self.nodes.len();
        self.nodes.push(Node { bounds, children, edge: ids[0] });
        id
    }

    fn visit(&self, id: usize, bounds: GridBox, out: &mut Vec<usize>) {
        work(Kind::Box);
        let node = &self.nodes[id];
        if !intersects(node.bounds, bounds) { return; }
        if let Some((left, right)) = node.children {
            self.visit(left, bounds, out);
            self.visit(right, bounds, out);
        } else { out.push(node.edge); }
    }

    // Integer source boxes are exact. ceil(E*SCALE)+2 is an outward-only
    // candidate pad for floating multiplication and reconstructed midpoints;
    // every witness still uses the unchanged E and a real-distance recheck.
    pub(super) fn near(&self, a: GridPoint, b: GridPoint, e: f64, out: &mut Vec<usize>) -> Result<(), ()> {
        let pad = (e * SCALE).ceil() + 2.0;
        if !pad.is_finite() || !(0.0..i64::MAX as f64).contains(&pad) { return Err(()); }
        let pad = pad as i64;
        let bounds = edge_box(a, b);
        self.query(GridBox {
            min: GridPoint { x: bounds.min.x.checked_sub(pad).ok_or(())?, y: bounds.min.y.checked_sub(pad).ok_or(())? },
            max: GridPoint { x: bounds.max.x.checked_add(pad).ok_or(())?, y: bounds.max.y.checked_add(pad).ok_or(())? },
        }, out);
        Ok(())
    }

    pub(super) fn point(p: GridPoint) -> Point2 { Point2::new(p.x as f64 / SCALE, p.y as f64 / SCALE) }

    #[cfg(test)]
    pub(super) fn use_brute_queries(&mut self) { self.brute = true; }

    // This lookup is used only for a midpoint independently proven >E away
    // from every boundary. Its parity matches Region::contains, with a ray
    // query that rounds its box outward instead of visiting every edge.
    pub(super) fn contains_clear(&self, p: Point2) -> Result<bool, ()> {
        let (x, y) = (p.x * SCALE, p.y * SCALE);
        if !x.is_finite() || !y.is_finite() { return Err(()); }
        let mut ids = Vec::new();
        let bounds = GridBox { min: GridPoint { x: x.floor() as i64 - 2, y: y.floor() as i64 - 2 },
            max: GridPoint { x: i64::MAX, y: y.ceil() as i64 + 2 } };
        self.query(bounds, &mut ids);
        let mut inside = false;
        for id in ids {
            work(Kind::Pip);
            let edge = &self.edges[id];
            let (a, b) = (Self::point(edge.a), Self::point(edge.b));
            if (a.y > p.y) != (b.y > p.y)
                && p.x < (b.x - a.x) * (p.y - a.y) / (b.y - a.y) + a.x {
                inside = !inside;
            }
        }
        Ok(inside)
    }
}

impl Boundary for Prepared {
    fn edges(&self) -> &[GridEdge] { &self.edges }
    fn rings(&self) -> &[Vec<GridPoint>] { &self.rings }
    fn query(&self, bounds: GridBox, out: &mut Vec<usize>) {
        #[cfg(test)]
        if self.brute {
            for id in 0..self.edges.len() { work(Kind::Box); out.push(id); }
            return;
        }
        if let Some(root) = self.root { self.visit(root, bounds, out); }
    }
    fn ray_query(&self, p: GridPoint, out: &mut Vec<usize>) {
        self.query(GridBox { min: p, max: GridPoint { x: i64::MAX, y: p.y } }, out);
    }
}

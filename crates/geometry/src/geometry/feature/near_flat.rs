//! Joins the fragments of one flat face that the weld took apart (#7170).
//! Provenance: own rule, plain region growing from the largest fragment
//! against a fitted plane; no outside source.
//!
//! The face split compares exact lattice planes. The weld moves each corner
//! by up to half a lattice step per axis, so the facets of a flat that is
//! not on an axis get different exact planes, and one STEP plane came out
//! as dozens of faces. Here the fragments (cells) of one smooth patch join
//! again when every corner, as it was before the weld, is within
//! [`NEAR_FLAT_MM`] of one plane. The test is always against the plane of
//! the whole group, never facet to facet, so a slow curve cannot creep in.
//! A group joins only when it is a flat of its own: it is its whole patch,
//! or it stands alone by the width rule of `flat`. The two halves of a strip
//! of a curved wall stay as they are. A cell that nothing joins keeps its
//! exact plane, and so its face id.

use std::collections::{BTreeSet, HashMap};

use super::{EdgeEntry, FLAT_WIDTH_RATIO, FacetGeom, Plane};
use crate::geometry::Triangle;

/// How far a corner may stand off the plane of its flat, in mm: two lattice
/// steps. The corners of a STEP plane were read at 1.6e-6 mm or less from it
/// (#7170); a real bend that a user must see is far larger.
pub(super) const NEAR_FLAT_MM: f64 = 2e-6;

/// Fits of one group before the last one is taken as it is.
const MAX_ROUNDS: usize = 8;

/// The plane of a joined group.
pub(super) struct Fit {
    pub normal: [f64; 3],
    pub offset: f64,
    /// Plane of the largest cell, on the side of `normal`: the projection
    /// and the ring orientation of the face.
    pub lead: Plane,
    /// The exact planes of all the cells, sorted: what patch ids hash.
    pub planes: Vec<Plane>,
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn corners(t: &Triangle) -> [[f64; 3]; 3] {
    [[t.a.x, t.a.y, t.a.z], [t.b.x, t.b.y, t.b.z], [t.c.x, t.c.y, t.c.z]]
}

/// Twice the area vector of a facet, from its corners before the weld.
fn area_vector(t: &Triangle) -> [f64; 3] {
    let [a, b, c] = corners(t);
    let e = |p: [f64; 3]| [p[0] - a[0], p[1] - a[1], p[2] - a[2]];
    let (u, v) = (e(b), e(c));
    [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]]
}

struct Cells<'a> {
    groups: &'a [Vec<u32>],
    facets: &'a [Triangle],
    near: Vec<Vec<usize>>,
}

impl Cells<'_> {
    fn points(&self, cell: usize) -> impl Iterator<Item = [f64; 3]> {
        self.groups[cell].iter().flat_map(|&t| corners(&self.facets[t as usize]))
    }

    /// Area-weighted unit normal of the cells, and the offset midway between
    /// their lowest and highest corner. `None` when no plane comes out.
    fn fit(&self, cells: &BTreeSet<usize>) -> Option<([f64; 3], f64)> {
        let mut n = [0.0; 3];
        for &t in cells.iter().flat_map(|&c| &self.groups[c]) {
            let v = area_vector(&self.facets[t as usize]);
            n = [n[0] + v[0], n[1] + v[1], n[2] + v[2]];
        }
        let m = dot(n, n).sqrt();
        if !(m > 0.0 && m.is_finite()) {
            return None;
        }
        let n = n.map(|x| x / m);
        let (lo, hi) = cells
            .iter()
            .flat_map(|&c| self.points(c))
            .map(|p| dot(n, p))
            .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), d| (lo.min(d), hi.max(d)));
        let off = 0.5 * (lo + hi);
        off.is_finite().then_some((n, off))
    }

    fn on(&self, cell: usize, (n, off): ([f64; 3], f64)) -> bool {
        self.points(cell).all(|p| (dot(n, p) - off).abs() <= NEAR_FLAT_MM)
    }

    /// The free cells that connect to `seed` on one plane, and that plane.
    /// The plane is fitted again to each larger group until it is stable.
    fn grow(&self, seed: usize, taken: &[bool]) -> Option<(BTreeSet<usize>, [f64; 3], f64)> {
        let mut group = BTreeSet::from([seed]);
        let mut plane = self.fit(&group)?;
        for _ in 0..MAX_ROUNDS {
            if !self.on(seed, plane) {
                return None;
            }
            let mut next = BTreeSet::from([seed]);
            let mut open = vec![seed];
            while let Some(c) = open.pop() {
                for &o in &self.near[c] {
                    if !taken[o] && !next.contains(&o) && self.on(o, plane) {
                        next.insert(o);
                        open.push(o);
                    }
                }
            }
            if next == group {
                break;
            }
            group = next;
            let again = self.fit(&group)?;
            // A fit that loses a member is no better: keep the plane that
            // every member was tested against.
            if !group.iter().all(|&c| self.on(c, again)) {
                break;
            }
            plane = again;
        }
        Some((group, plane.0, plane.1))
    }
}

/// Which groups of cells are flats of their own? `group` names the group of
/// each facet. A group that is its whole patch is one; the others compare
/// their width (2 x area / perimeter) with the median group of the patch, as
/// `flat::standing` does with faces.
fn flats(
    group: &[usize],
    n: usize,
    geoms: &[FacetGeom],
    patch: &[u32],
    edges: &[((u32, u32), EdgeEntry)],
    verts: &[[f64; 3]],
) -> Vec<bool> {
    let mut area = vec![0.0; n];
    let mut rim = vec![0.0; n];
    let mut of_patch: HashMap<u32, BTreeSet<usize>> = HashMap::new();
    for (t, &g) in group.iter().enumerate() {
        area[g] += geoms[t].area;
        of_patch.entry(patch[t]).or_default().insert(g);
    }
    for ((a, b), e) in edges {
        let on: BTreeSet<usize> = e.facets.iter().take(e.count.min(3) as usize).map(|&t| group[t as usize]).collect();
        if on.len() == 1 && e.count >= 2 {
            continue; // a seam inside one group
        }
        let (p, q) = (verts[*a as usize], verts[*b as usize]);
        let d = [p[0] - q[0], p[1] - q[1], p[2] - q[2]];
        for g in on {
            rim[g] += dot(d, d).sqrt();
        }
    }
    let width = |g: usize| {
        let w = 2.0 * area[g] / rim[g];
        if w.is_finite() { w } else { 0.0 }
    };
    let mut out = vec![false; n];
    for members in of_patch.values() {
        let mut ws: Vec<f64> = members.iter().map(|&g| width(g)).collect();
        ws.sort_by(f64::total_cmp);
        let median = ws[(ws.len() - 1) / 2];
        for &g in members {
            out[g] = members.len() == 1 || (median > 0.0 && width(g) >= FLAT_WIDTH_RATIO * median);
        }
    }
    out
}

/// Join the cells (facet lists, one exact plane each) of one flat face.
/// `patch` is the smooth patch root of each facet. The result is in the order
/// of the first facet; `None` marks a cell that keeps its exact plane.
pub(super) fn join(
    groups: Vec<Vec<u32>>,
    facets: &[Triangle],
    geoms: &[FacetGeom],
    patch: &[u32],
    edges: &[((u32, u32), EdgeEntry)],
    verts: &[[f64; 3]],
) -> Vec<(Vec<u32>, Option<Fit>)> {
    let plane_of = |g: &[u32]| g.first().and_then(|&t| geoms[t as usize].plane);
    let mut cell_of = vec![0usize; facets.len()];
    for (i, g) in groups.iter().enumerate() {
        for &t in g {
            cell_of[t as usize] = i;
        }
    }
    let mut near: Vec<Vec<usize>> = vec![Vec::new(); groups.len()];
    for (_, e) in edges.iter().filter(|(_, e)| e.count == 2) {
        let [t, u, _] = e.facets.map(|t| t as usize);
        let (a, b) = (cell_of[t], cell_of[u]);
        if a != b && patch[t] == patch[u] {
            near[a].push(b);
            near[b].push(a);
        }
    }
    // Largest cell first; the exact plane breaks a tie, so the order of the
    // facets in the file decides nothing.
    let mut order: Vec<(f64, Plane, usize)> = groups
        .iter()
        .enumerate()
        .filter(|(i, _)| !near[*i].is_empty())
        .filter_map(|(i, g)| {
            let mut areas: Vec<f64> = g.iter().map(|&t| geoms[t as usize].area).collect();
            areas.sort_by(f64::total_cmp);
            Some((areas.iter().sum(), plane_of(g)?, i))
        })
        .collect();
    order.sort_by(|x, y| y.0.total_cmp(&x.0).then_with(|| (x.1.0, x.1.1).cmp(&(y.1.0, y.1.1))));

    // Every group that one plane holds, named by its seed cell.
    let cells = Cells { groups: &groups, facets, near };
    let mut seed_of: Vec<usize> = (0..groups.len()).collect();
    let mut taken = vec![false; groups.len()];
    let mut found = Vec::new();
    for (_, lead, seed) in order {
        if taken[seed] {
            continue;
        }
        let Some((members, normal, offset)) = cells.grow(seed, &taken) else { continue };
        if members.len() < 2 {
            continue;
        }
        for &c in &members {
            taken[c] = true;
            seed_of[c] = seed;
        }
        found.push((seed, members, lead, normal, offset));
    }
    // The groups that are flats of their own become faces.
    let group: Vec<usize> = cell_of.iter().map(|&c| seed_of[c]).collect();
    let keep = if found.is_empty() { Vec::new() } else { flats(&group, groups.len(), geoms, patch, edges, verts) };
    let mut gone = vec![false; groups.len()];
    let mut out: Vec<(Vec<u32>, Option<Fit>)> = Vec::with_capacity(groups.len());
    for (_, members, lead, normal, offset) in found.into_iter().filter(|f| keep[f.0]) {
        // One sign for a flat, whatever the noise in a component near zero.
        let flip = normal.iter().find(|x| x.abs() > 1e-6).is_some_and(|x| *x < 0.0);
        let s = if flip { -1.0 } else { 1.0 };
        let normal = normal.map(|x| x * s);
        let against = dot(lead.0.map(|x| x as f64), normal) < 0.0;
        let lead = if against { Plane(lead.0.map(|x| -x), -lead.1) } else { lead };
        let mut planes: Vec<Plane> = members.iter().filter_map(|&c| plane_of(&groups[c])).collect();
        planes.sort_unstable_by_key(|p| (p.0, p.1));
        let mut list: Vec<u32> = members.iter().flat_map(|&c| groups[c].iter().copied()).collect();
        list.sort_unstable();
        for &c in &members {
            gone[c] = true;
        }
        out.push((list, Some(Fit { normal, offset: offset * s, lead, planes })));
    }
    out.extend(groups.into_iter().zip(gone).filter(|(_, gone)| !gone).map(|(g, _)| (g, None)));
    out.sort_by_key(|(g, _)| g.first().copied());
    out
}

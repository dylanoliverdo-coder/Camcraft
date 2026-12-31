//! Thread plug steps (#6374 S5): validation of the set, the end faces as
//! planar facet groups, their boundary loops, which loop belongs to which
//! thread end, the bore circles and the bore walls. Provenance: our own
//! design notes (plan 6.6), plain half-edge walks.

use std::collections::{BTreeMap, HashSet};

use super::fill::{self, FaceLoop};
use super::topo::Topo;
use super::{bore_segments, PlugCause, PlugError, PlugOptions, PlugThread, Plugged};
use super::{PLUG_END_SQUARE_DEG, PLUG_MAX_CHORD_MM, PLUG_MAX_PITCH_MM, PLUG_PLANE_TOL_MM, PLUG_RADIUS_TOL_MM};
use crate::geometry::{Point3, Triangle};

pub(crate) fn add(p: Point3, q: Point3) -> Point3 {
    Point3::new(p.x + q.x, p.y + q.y, p.z + q.z)
}
pub(crate) fn scale(p: Point3, s: f64) -> Point3 {
    Point3::new(p.x * s, p.y * s, p.z * s)
}
pub(crate) fn unit(p: Point3) -> Option<Point3> {
    let l = p.dot(p).sqrt();
    (l.is_finite() && l > 1e-12).then(|| scale(p, 1.0 / l))
}

/// One end face: its unit normal, its plane offset, and its boundary loops
/// with the thread (index in the set) that each loop meets.
type EndFace = (Point3, f64, Vec<(Vec<usize>, Option<usize>)>);

/// One thread of the set, checked, with its unit axis and frame.
pub(crate) struct Thr<'a> {
    pub t: &'a PlugThread,
    pub d: Point3,
    pub u: Point3,
    pub v: Point3,
    pub segs: usize,
    pub facets: HashSet<usize>,
}

impl Thr<'_> {
    /// Axial position and radial distance of `p`.
    pub(crate) fn sr(&self, p: Point3) -> (f64, f64) {
        let w = p - self.t.axis_origin;
        let s = w.dot(self.d);
        let r = w - scale(self.d, s);
        (s, r.dot(r).sqrt())
    }
}

fn finite(x: f64, what: &'static str, id: u32) -> Result<f64, PlugError> {
    if x.is_finite() { Ok(x) } else { Err(PlugError::of(id, PlugCause::BadNumber(what))) }
}

/// Check each thread of the sorted set; refuse the first bad one.
pub(crate) fn validate<'a>(original: &[Triangle], set: &[&'a PlugThread], opts: PlugOptions) -> Result<Vec<Thr<'a>>, PlugError> {
    if !(opts.chord_mm.is_finite() && opts.chord_mm > 0.0 && opts.chord_mm <= PLUG_MAX_CHORD_MM) {
        return Err(PlugError::all(PlugCause::BadNumber("chord tolerance")));
    }
    let mut out: Vec<Thr<'a>> = Vec::with_capacity(set.len());
    let mut owner: BTreeMap<usize, (u32, bool)> = BTreeMap::new();
    for &t in set {
        let id = t.id;
        if out.iter().any(|o| o.t.id == id) {
            return Err(PlugError::of(id, PlugCause::DuplicateId));
        }
        if !(t.axis_origin.is_finite() && t.axis_dir.is_finite()) {
            return Err(PlugError::of(id, PlugCause::BadNumber("axis")));
        }
        let d = unit(t.axis_dir).ok_or(PlugError::of(id, PlugCause::BadNumber("axis direction")))?;
        let (bottom, top) = (finite(t.bottom, "bottom", id)?, finite(t.top, "top", id)?);
        let (rc, rr) = (finite(t.crest_radius, "crest radius", id)?, finite(t.root_radius, "root radius", id)?);
        let p = finite(t.pitch, "pitch", id)?;
        let (wr, wc) = (finite(t.root_width, "root width", id)?, finite(t.crest_width, "crest width", id)?);
        let rb = finite(t.bore_radius, "bore radius", id)?;
        if top <= bottom {
            return Err(PlugError::of(id, PlugCause::BadNumber("extent")));
        }
        if !(rc > 0.0 && rr > rc) {
            return Err(PlugError::of(id, PlugCause::BadNumber("radii")));
        }
        if !(p > 0.0 && p <= PLUG_MAX_PITCH_MM && wr >= 0.0 && wc >= 0.0 && wr + wc < p) {
            return Err(PlugError::of(id, PlugCause::BadNumber("profile")));
        }
        if rb < rc - PLUG_RADIUS_TOL_MM {
            return Err(PlugError::of(id, PlugCause::BoreBelowCrest));
        }
        if rb >= rr {
            return Err(PlugError::of(id, PlugCause::BoreAtRoot));
        }
        if t.thread_facets.is_empty() || t.end_facets.is_empty() {
            return Err(PlugError::of(id, PlugCause::NoFacets));
        }
        for (list, is_end) in [(&t.thread_facets, false), (&t.end_facets, true)] {
            for &f in list.iter() {
                if f >= original.len() {
                    return Err(PlugError::of(id, PlugCause::FacetOutOfRange));
                }
                match owner.get(&f) {
                    // An end face may be shared by two threads; nothing else.
                    Some(&(_, true)) if is_end => {}
                    Some(&(o, false)) if o == id && !is_end => {}
                    Some(_) => return Err(PlugError::of(id, PlugCause::FacetShared)),
                    None => {
                        owner.insert(f, (id, is_end));
                    }
                }
            }
        }
        let seed = if d.x.abs() <= d.y.abs() && d.x.abs() <= d.z.abs() {
            Point3::new(1.0, 0.0, 0.0)
        } else if d.y.abs() <= d.z.abs() {
            Point3::new(0.0, 1.0, 0.0)
        } else {
            Point3::new(0.0, 0.0, 1.0)
        };
        let u = unit(d.cross(seed)).ok_or(PlugError::of(id, PlugCause::BadNumber("axis direction")))?;
        let v = d.cross(u);
        let segs = bore_segments(rb, opts.chord_mm).ok_or(PlugError::of(id, PlugCause::BadNumber("bore radius")))?;
        let facets = t.thread_facets.iter().copied().collect();
        out.push(Thr { t, d, u, v, segs, facets });
    }
    Ok(out)
}

/// Build the plugged facets (post-conditions not yet run).
pub(crate) fn build(original: &[Triangle], topo: &Topo, set: &[Thr<'_>], opts: PlugOptions) -> Result<Plugged, PlugError> {
    let thread_of = |f: usize| set.iter().position(|t| t.facets.contains(&f));
    let ends: HashSet<usize> = set.iter().flat_map(|t| t.t.end_facets.iter().copied()).collect();
    let nb = |f: usize, k: usize| -> Result<usize, PlugError> {
        let t = topo.tris[f];
        topo.edge.get(&(t[(k + 1) % 3], t[k])).copied().ok_or(PlugError::all(PlugCause::InputNotClosed))
    };
    // Each thread facet borders only its own thread and its end faces.
    for (i, th) in set.iter().enumerate() {
        let own_ends: HashSet<usize> = th.t.end_facets.iter().copied().collect();
        for &f in &th.t.thread_facets {
            for k in 0..3 {
                let g = nb(f, k)?;
                if !(thread_of(g) == Some(i) || own_ends.contains(&g)) {
                    return Err(PlugError::of(th.t.id, PlugCause::CutByFeature));
                }
            }
        }
    }
    // The end faces as groups of edge-connected end facets.
    let mut sorted: Vec<usize> = ends.iter().copied().collect();
    sorted.sort_unstable();
    let mut group: BTreeMap<usize, usize> = BTreeMap::new();
    let mut groups: Vec<Vec<usize>> = Vec::new();
    for &f in &sorted {
        if group.contains_key(&f) {
            continue;
        }
        let gi = groups.len();
        let mut stack = vec![f];
        let mut members = Vec::new();
        group.insert(f, gi);
        while let Some(x) = stack.pop() {
            members.push(x);
            for k in 0..3 {
                let g = nb(x, k)?;
                if ends.contains(&g) && !group.contains_key(&g) {
                    group.insert(g, gi);
                    stack.push(g);
                }
            }
        }
        members.sort_unstable();
        groups.push(members);
    }
    let first_user = |f: usize| set.iter().find(|t| t.t.end_facets.contains(&f)).map_or(0, |t| t.t.id);
    let mut slots: Vec<[Option<(usize, usize)>; 2]> = vec![[None, None]; set.len()];
    let mut faces: Vec<EndFace> = Vec::new();
    for (gi, members) in groups.iter().enumerate() {
        let id = first_user(members[0]);
        let (n, d0) = plane(topo, members).ok_or(PlugError::of(id, PlugCause::EndNotSquare))?;
        let mut loops = Vec::new();
        for lp in boundary_loops(topo, members, &group, gi, id)? {
            let mut hit: Option<usize> = None;
            let mut other = false;
            for k in 0..lp.len() {
                let g = topo.edge.get(&(lp[(k + 1) % lp.len()], lp[k])).copied().ok_or(PlugError::of(id, PlugCause::InputNotClosed))?;
                match thread_of(g) {
                    Some(i) if hit.is_none_or(|h| h == i) => hit = Some(i),
                    // Guard, not reachable: two threads on one loop meet at a
                    // loop vertex; without a pinch (refused above) the facets
                    // around it outside the face form one edge-connected fan,
                    // so a thread facet would border a foreign facet, which
                    // the cut-by-feature check refuses first.
                    Some(i) => return Err(PlugError::of(set[i].t.id, PlugCause::EndLoopAmbiguous)),
                    None => other = true,
                }
            }
            if let Some(i) = hit {
                let th = &set[i];
                if other {
                    return Err(PlugError::of(th.t.id, PlugCause::CutByFeature));
                }
                if n.dot(th.d).abs() < PLUG_END_SQUARE_DEG.to_radians().cos() {
                    return Err(PlugError::of(th.t.id, PlugCause::EndNotSquare));
                }
                let (mut s_sum, mut ok) = (0.0, true);
                for &v in &lp {
                    let (s, r) = th.sr(topo.pos[v]);
                    s_sum += s;
                    ok &= r >= th.t.crest_radius - PLUG_RADIUS_TOL_MM && r <= th.t.root_radius + PLUG_RADIUS_TOL_MM;
                }
                if !ok {
                    return Err(PlugError::of(th.t.id, PlugCause::EndLoopMissing));
                }
                let s = s_sum / lp.len() as f64;
                let end = usize::from((s - th.t.top).abs() < (s - th.t.bottom).abs());
                if slots[i][end].is_some() {
                    return Err(PlugError::of(th.t.id, PlugCause::EndLoopAmbiguous));
                }
                slots[i][end] = Some((faces.len(), loops.len()));
            }
            loops.push((lp, hit));
        }
        faces.push((n, d0, loops));
    }
    // The bore circles, projected along the axis onto their end planes.
    let mut pos: Vec<Point3> = topo.pos.clone();
    let mut rings: Vec<[Vec<usize>; 2]> = Vec::with_capacity(set.len());
    for (i, th) in set.iter().enumerate() {
        let mut both: [Vec<usize>; 2] = [Vec::new(), Vec::new()];
        for end in 0..2 {
            let (fi, _) = slots[i][end].ok_or(PlugError::of(th.t.id, PlugCause::EndLoopMissing))?;
            let (n, d0, _) = &faces[fi];
            let s = if end == 0 { th.t.bottom } else { th.t.top };
            let c = add(th.t.axis_origin, scale(th.d, s));
            for k in 0..th.segs {
                let a = std::f64::consts::TAU * k as f64 / th.segs as f64;
                let q = add(c, add(scale(th.u, th.t.bore_radius * a.cos()), scale(th.v, th.t.bore_radius * a.sin())));
                let q = add(q, scale(th.d, (d0 - n.dot(q)) / n.dot(th.d)));
                both[end].push(pos.len());
                pos.push(q);
            }
        }
        rings.push(both);
    }
    // Fill each end face that holds a replaced loop; keep the others.
    let mut removed: HashSet<usize> = set.iter().flat_map(|t| t.facets.iter().copied()).collect();
    let mut new_facets: Vec<Triangle> = Vec::new();
    for (fi, (n, _, loops)) in faces.iter().enumerate() {
        if loops.iter().all(|(_, h)| h.is_none()) {
            continue;
        }
        removed.extend(groups[fi].iter().copied());
        let mut face_loops: Vec<FaceLoop> = Vec::with_capacity(loops.len());
        let mut id = 0;
        for (li, (lp, h)) in loops.iter().enumerate() {
            match h {
                Some(i) => {
                    let end = usize::from(slots[*i][1] == Some((fi, li)));
                    id = set[*i].t.id;
                    face_loops.push(FaceLoop { ids: rings[*i][end].clone(), circle: Some(*i) });
                }
                None => face_loops.push(FaceLoop { ids: lp.clone(), circle: None }),
            }
        }
        for [a, b, c] in fill::fill(&pos, *n, face_loops, set, id, opts.max_face_vertices)? {
            new_facets.push(Triangle::new(pos[a], pos[b], pos[c]));
        }
    }
    // The bore walls, wound with the normal toward the axis.
    for (i, th) in set.iter().enumerate() {
        let (lo, hi) = (&rings[i][0], &rings[i][1]);
        let n = th.segs;
        for k in 0..n {
            let j = (k + 1) % n;
            let (b0, b1, t0, t1) = (pos[lo[k]], pos[lo[j]], pos[hi[k]], pos[hi[j]]);
            let mid = scale(add(add(b0, b1), add(t0, t1)), 0.25);
            let w = mid - th.t.axis_origin;
            let radial = w - scale(th.d, w.dot(th.d));
            let toward = (b1 - b0).cross(t1 - b0).dot(radial) < 0.0;
            if toward {
                new_facets.push(Triangle::new(b0, b1, t1));
                new_facets.push(Triangle::new(b0, t1, t0));
            } else {
                new_facets.push(Triangle::new(b0, t1, b1));
                new_facets.push(Triangle::new(b0, t0, t1));
            }
        }
    }
    let mut facets = Vec::with_capacity(original.len() + new_facets.len());
    let mut map = Vec::with_capacity(original.len());
    for (f, t) in original.iter().enumerate() {
        if removed.contains(&f) {
            map.push(None);
        } else {
            map.push(Some(facets.len()));
            facets.push(*t);
        }
    }
    facets.extend(new_facets);
    Ok(Plugged { facets, map, bores: set.iter().map(|t| (t.t.id, t.segs)).collect() })
}

/// The unit normal (area weighted, along the facet winding) and offset of
/// a flat end face, or `None` when a facet or a vertex is off the plane.
fn plane(topo: &Topo, members: &[usize]) -> Option<(Point3, f64)> {
    let mut sum = Point3::ZERO;
    for &f in members {
        let [a, b, c] = topo.tris[f].map(|v| topo.pos[v]);
        sum = add(sum, (b - a).cross(c - a));
    }
    let n = unit(sum)?;
    let cos = PLUG_END_SQUARE_DEG.to_radians().cos();
    let d0 = n.dot(topo.pos[topo.tris[members[0]][0]]);
    for &f in members {
        let [a, b, c] = topo.tris[f].map(|v| topo.pos[v]);
        if unit((b - a).cross(c - a)).is_none_or(|m| m.dot(n) < cos) {
            return None;
        }
        if [a, b, c].iter().any(|p| (n.dot(*p) - d0).abs() > PLUG_PLANE_TOL_MM) {
            return None;
        }
    }
    Some((n, d0))
}

/// The boundary loops of one end face, each along the facet winding.
fn boundary_loops(topo: &Topo, members: &[usize], group: &BTreeMap<usize, usize>, gi: usize, id: u32) -> Result<Vec<Vec<usize>>, PlugError> {
    let mut next: BTreeMap<usize, usize> = BTreeMap::new();
    for &f in members {
        let t = topo.tris[f];
        for k in 0..3 {
            let (a, b) = (t[k], t[(k + 1) % 3]);
            let g = topo.edge.get(&(b, a)).copied().ok_or(PlugError::of(id, PlugCause::InputNotClosed))?;
            if group.get(&g) != Some(&gi) && next.insert(a, b).is_some() {
                return Err(PlugError::of(id, PlugCause::PinchVertex));
            }
        }
    }
    let mut loops = Vec::new();
    let mut seen: HashSet<usize> = HashSet::new();
    for &start in next.keys() {
        if seen.contains(&start) {
            continue;
        }
        let mut lp = Vec::new();
        let mut v = start;
        loop {
            // Guard, not reachable: the boundary of a facet set is a cycle,
            // so each vertex has as many boundary edges in as out; with at
            // most one out (checked above) every walk closes on its start.
            if !seen.insert(v) || lp.len() > next.len() {
                return Err(PlugError::of(id, PlugCause::PinchVertex));
            }
            lp.push(v);
            v = *next.get(&v).ok_or(PlugError::of(id, PlugCause::FillFailed))?;
            if v == start {
                break;
            }
        }
        loops.push(lp);
    }
    Ok(loops)
}

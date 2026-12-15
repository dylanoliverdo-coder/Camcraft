//! The inner-gap check of a sheet's mesh (#2909): open sides of one face that
//! run along an open side of a different face, not stitched, are a crack
//! inside the sheet, not its own boundary; the sheet gets one note that
//! names each such face pair and the widest distance.
//! Provenance: our own design; open sides by textbook mesh topology (a side
//! used by one triangle), point-to-segment distance from elementary vector
//! geometry, a uniform grid as a textbook spatial hash. No HSMWorks material
//! consulted.

use std::collections::{BTreeMap, HashMap};

use solidcore::kernel::CancelToken;

use crate::P3;
use crate::machining_mesh::{MachiningMesh, MeshRefusal};

/// The least reach (mm): free edges of two faces closer than this run side
/// by side. The reach is `max(MIN_REACH_MM, 4 * tol_mm)`, with `tol_mm` the
/// tolerance `sheet_mesh` meshed at: two polylines of one curve each lie
/// within `tol_mm` of it.
pub const MIN_REACH_MM: f64 = 0.1;

/// The most grid entries the check makes; past it the check is not run and
/// the sheet gets a note that says so.
const MAX_GRID_ENTRIES: usize = 4_000_000;

/// The cancel token is read once for this many pair tests or grid inserts.
const CANCEL_EVERY: usize = 65_536;

/// Two sides this close to parallel (|cos| of their angle) can be the two
/// sides of one crack.
const MIN_PARALLEL_COS: f64 = 0.9;

/// A side shorter than this (mm) has no direction to judge and is skipped:
/// far under the weld's own snap grid.
const MIN_SIDE_MM: f64 = 1e-9;

/// Face pairs named in the note; the rest are counted.
const MAX_PAIRS_NAMED: usize = 8;

const STAGE: &str = "checking sheet gaps";

/// The reach of the check at the mesh tolerance `tol_mm` (mm).
#[must_use]
pub fn reach_mm(tol_mm: f64) -> f64 {
    let four = 4.0 * tol_mm;
    if four.is_finite() && four > MIN_REACH_MM { four } else { MIN_REACH_MM }
}

struct Side {
    a: P3,
    b: P3,
    face: u32,
}

fn sub(p: P3, q: P3) -> P3 {
    [p[0] - q[0], p[1] - q[1], p[2] - q[2]]
}

fn dot(p: P3, q: P3) -> f64 {
    p[0] * q[0] + p[1] * q[1] + p[2] * q[2]
}

/// Points in x, then y, then z order (`total_cmp`: no NaN panics).
fn lexi(p: P3, q: P3) -> std::cmp::Ordering {
    p[0].total_cmp(&q[0]).then(p[1].total_cmp(&q[1])).then(p[2].total_cmp(&q[2]))
}

/// Every side used by exactly one triangle, with that triangle's face;
/// sides too short to have a direction are left out.
fn open_sides(mesh: &MachiningMesh) -> Vec<Side> {
    let mut count: HashMap<(u32, u32), (u32, u32)> = HashMap::new();
    for (t, f) in mesh.triangles.iter().zip(&mesh.tri_face) {
        for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
            let e = count.entry((a.min(b), a.max(b))).or_insert((0, *f));
            e.0 = e.0.saturating_add(1);
        }
    }
    let mut out: Vec<Side> = count
        .into_iter()
        .filter(|(_, (n, _))| *n == 1)
        .filter_map(|((i, j), (_, face))| {
            let a = *mesh.positions.get(i as usize)?;
            let b = *mesh.positions.get(j as usize)?;
            let d = sub(b, a);
            let len = dot(d, d).sqrt();
            (len.is_finite() && len > MIN_SIDE_MM).then_some(Side { a, b, face })
        })
        .collect();
    // HashMap order is not stable: sort so the note is the same each run.
    out.sort_by(|p, q| p.face.cmp(&q.face).then(p.a.partial_cmp(&q.a).unwrap_or(std::cmp::Ordering::Equal)));
    out
}

fn cell_of(p: P3, cell: f64) -> [i64; 3] {
    // Positions are finite (the mesher measured them); the clamp keeps the
    // cast in range for any input.
    p.map(|c| (c / cell).floor().clamp(-1e15, 1e15) as i64)
}

/// One note when the sheet has open sides inside it, or when it is too
/// large to check; `None` when its open sides are all its own boundary.
/// Refused only when `stop` fires.
pub(super) fn inner_gap_note(mesh: &MachiningMesh, tol_mm: f64, stop: &CancelToken) -> Result<Option<String>, MeshRefusal> {
    let reach = reach_mm(tol_mm);
    let sides = open_sides(mesh);
    if sides.len() < 2 {
        return Ok(None);
    }
    // Each side is sampled at most one cell apart, so a long side spreads
    // over many small cells and never makes one cell coarse.
    let samples = |s: &Side| -> usize {
        let len = dot(sub(s.b, s.a), sub(s.b, s.a)).sqrt();
        let n = (len / reach).ceil();
        if n.is_finite() && n < MAX_GRID_ENTRIES as f64 { (n as usize).max(1) } else { MAX_GRID_ENTRIES }
    };
    let entries = sides.iter().fold(0usize, |acc, s| acc.saturating_add(samples(s).saturating_add(1)));
    if entries > MAX_GRID_ENTRIES {
        let length: f64 = sides.iter().map(|s| dot(sub(s.b, s.a), sub(s.b, s.a)).sqrt()).sum();
        return Ok(Some(format!(
            "the free edges of the sheet were not checked for gaps between its faces: {length:.0} mm of free edge is too long for the check"
        )));
    }
    let mut grid: HashMap<[i64; 3], Vec<u32>> = HashMap::new();
    let mut work = 0usize;
    let tick = |work: &mut usize| -> Result<(), MeshRefusal> {
        *work = work.saturating_add(1);
        if work.is_multiple_of(CANCEL_EVERY) && stop.is_cancelled() {
            return Err(MeshRefusal::TimedOut(STAGE));
        }
        Ok(())
    };
    for (j, s) in sides.iter().enumerate() {
        let id = u32::try_from(j).unwrap_or(u32::MAX);
        let n = samples(s);
        let d = sub(s.b, s.a);
        for k in 0..=n {
            tick(&mut work)?;
            let t = k as f64 / n as f64;
            let p = [s.a[0] + d[0] * t, s.a[1] + d[1] * t, s.a[2] + d[2] * t];
            let list = grid.entry(cell_of(p, reach)).or_default();
            if list.last() != Some(&id) {
                list.push(id);
            }
        }
    }
    // Every side takes the role of A in turn (both directions): where the
    // two faces split the crack at different points, one direction's foot
    // may land on an end of the other side.
    // Per face pair: the widest distance, and the least crack point found
    // (lexicographic): the pairs are named in crack-point order, the same
    // in every member order of the shell (#2903).
    let mut pairs: BTreeMap<(u32, u32), (f64, P3)> = BTreeMap::new();
    let mut seen: Vec<usize> = vec![usize::MAX; sides.len()];
    for (i, a) in sides.iter().enumerate() {
        let da = sub(a.b, a.a);
        let la = dot(da, da).sqrt();
        let m = [a.a[0] + da[0] * 0.5, a.a[1] + da[1] * 0.5, a.a[2] + da[2] * 0.5];
        let c = cell_of(m, reach);
        for dx in -2..=2_i64 {
            for dy in -2..=2_i64 {
                for dz in -2..=2_i64 {
                    let key = [c[0].saturating_add(dx), c[1].saturating_add(dy), c[2].saturating_add(dz)];
                    let Some(list) = grid.get(&key) else { continue };
                    for &j in list {
                        let Some(slot) = seen.get_mut(j as usize) else { continue };
                        if *slot == i {
                            continue;
                        }
                        *slot = i;
                        let Some(b) = sides.get(j as usize) else { continue };
                        if b.face == a.face {
                            continue;
                        }
                        tick(&mut work)?;
                        let db = sub(b.b, b.a);
                        let lb2 = dot(db, db);
                        let lb = lb2.sqrt();
                        // Both lengths are past MIN_SIDE_MM (open_sides).
                        let t = dot(sub(m, b.a), db) / lb2;
                        if !(t > 0.0 && t < 1.0) {
                            continue;
                        }
                        let foot = [b.a[0] + db[0] * t, b.a[1] + db[1] * t, b.a[2] + db[2] * t];
                        let off = sub(m, foot);
                        let dist = dot(off, off).sqrt();
                        if dist.is_nan() || dist > reach || (dot(da, db).abs() / (la * lb)) < MIN_PARALLEL_COS {
                            continue;
                        }
                        let (w, at) = pairs.entry((a.face.min(b.face), a.face.max(b.face))).or_insert((0.0, m));
                        *w = w.max(dist);
                        if lexi(m, *at).is_lt() {
                            *at = m;
                        }
                    }
                }
            }
        }
    }
    if pairs.is_empty() {
        return Ok(None);
    }
    let mut order: Vec<_> = pairs.iter().collect();
    order.sort_by(|x, y| lexi(x.1.1, y.1.1).then(x.0.cmp(y.0)));
    let named: Vec<String> = order
        .into_iter()
        .take(MAX_PAIRS_NAMED)
        .map(|((p, q), (w, _))| format!("face {} and face {} ({w:.3} mm apart)", p.saturating_add(1), q.saturating_add(1)))
        .collect();
    let more = pairs.len().saturating_sub(MAX_PAIRS_NAMED);
    let tail = if more > 0 { format!(", and {more} more face pair(s)") } else { String::new() };
    Ok(Some(format!(
        "open sides inside the sheet: the free edges of {}{tail} run side by side within {reach:.3} mm, not stitched (a crack in the mesh)",
        named.join(", ")
    )))
}

//! #10167: no grant of a thread bore is wider than the rule it replaced. That rule
//! (by shape alone, and over shared edges of wall facets) is kept here as the judge,
//! and random holes are read by both, facet by facet. With it the shapes that a
//! wider grant let through, and the small rounds that a narrower one refused.
//!
//! Provenance: clean-room synthetic mesh fixtures over our solid law.

use std::collections::HashMap;

use super::own_wall_tests::{MOUTH, R, body, both_kinds, m3, rings, turn};
use super::*;
use crate::geo2d::SCALE;
use crate::verify::thread_opening::wall::wall_facets;

/// M3 x 0.5 for a wire insert: the model draws the nominal circle.
fn sti(top: f64, exit: Option<f64>, floor: Option<f64>) -> ThreadBore {
    ThreadBore { minor: 1.5648, major: 1.8354, insert: Some(1.5), ..m3(top, exit, floor) }
}

fn heights(t: &Triangle) -> (f64, f64) {
    (t.a.z.min(t.b.z).min(t.c.z), t.a.z.max(t.b.z).max(t.c.z))
}

/// The rule before #10167 on one circle: shape and height of the facet alone.
fn old_on(b: &ThreadBore, t: &Triangle, circle: f64, wall_only: bool) -> Option<f64> {
    let (nearest, wall) = b.wall_probe(t, circle)?;
    let (lo, hi) = heights(t);
    if wall_only {
        return wall.then_some(nearest);
    }
    if wall {
        return (!b.exit.is_some_and(|e| hi <= e + WALL_BAND && lo < e - WALL_BAND)).then_some(nearest);
    }
    let on = |r: f64| (r - circle).abs() <= (WALL_BAND_SHARE * circle).max(WALL_BAND);
    (lo >= b.top - WALL_BAND || b.exit.is_some_and(|e| b.at_exit(t, e, on))).then_some(nearest)
}

fn old_reach(b: &ThreadBore, t: &Triangle, wall_only: bool) -> Option<f64> {
    b.insert.and_then(|n| old_on(b, t, n, wall_only).map(|w| (w + b.minor - n).min(b.minor)))
        .or_else(|| old_on(b, t, b.minor, wall_only))
}

/// The radius that the rule before #10167 granted to each facet.
fn old_grants(faces: &[Triangle], b: &ThreadBore) -> Vec<Option<f64>> {
    let walls: Vec<Option<f64>> = faces.iter().map(|t| old_reach(b, t, true)).collect();
    let Some(exit) = b.exit else { return faces.iter().map(|t| old_reach(b, t, false)).collect() };
    let key = |p: Point3| [p.x, p.y, p.z].map(|v| (v * SCALE).round() as i64);
    let mut edges: HashMap<_, Vec<(usize, bool)>> = HashMap::new();
    for (i, t) in faces.iter().enumerate() {
        for (p, q) in [(t.a, t.b), (t.b, t.c), (t.c, t.a)] {
            let (p, q) = (key(p), key(q));
            edges.entry(if p < q { (p, q) } else { (q, p) }).or_default().push((i, p < q));
        }
    }
    let mut own: Vec<bool> = faces.iter().zip(&walls).map(|(t, w)| {
        let (lo, hi) = heights(t);
        w.is_some() && hi > exit + WALL_BAND && lo < b.top + WALL_BAND
            && (lo >= exit - WALL_BAND || hi >= b.top - WALL_BAND || hi - exit >= 0.5 * (b.top - exit))
    }).collect();
    loop {
        let before = own.iter().filter(|o| **o).count();
        for uses in edges.values() {
            if let [(a, f), (c, g)] = uses[..] && f != g && own[a] != own[c] && walls[a].is_some() && walls[c].is_some() {
                own[a] = true;
                own[c] = true;
            }
        }
        if own.iter().filter(|o| **o).count() == before {
            break;
        }
    }
    (0..faces.len()).map(|i| if walls[i].is_some() { walls[i].filter(|_| own[i]) } else { old_reach(b, &faces[i], false) }).collect()
}

/// The widest radius that this law grants to each facet, at any height.
fn new_grants(faces: &[Triangle], b: &ThreadBore) -> Vec<Option<f64>> {
    let map = wall_facets(faces, &[*b]);
    faces.iter().enumerate().map(|(i, t)| {
        let other = b.vertical_wall_reach(t).is_none().then(|| b.reach(t)).flatten();
        map.get(&i).into_iter().flatten().map(|g| g.wall).chain(other).reduce(f64::max)
    }).collect()
}

fn rounded(faces: &[Triangle], grid: f64) -> Vec<Triangle> {
    let g = |v: f64| (v / grid).round() * grid;
    let r = |p: Point3| Point3::new(g(p.x), g(p.y), g(p.z));
    faces.iter().map(|t| Triangle::new(r(t.a), r(t.b), r(t.c))).filter(|t| {
        let n = (t.b - t.a).cross(t.c - t.a);
        n.dot(n) > 1e-18
    }).collect()
}

/// A round of radius `rho` up to `full` degrees in `n` rings from `(r, z)`, from the top down.
fn round(r: f64, z: f64, rho: f64, full: f64, n: usize) -> Vec<(f64, f64)> {
    (0..=n).rev().map(|k| (full * k as f64 / n as f64).to_radians()).map(|a| (r + rho * (1.0 - a.cos()), z + rho * a.sin())).collect()
}

#[test]
fn no_grant_is_wider_than_the_rule_before() {
    let mut state = 10167u64;
    let mut unit = || {
        state = state.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (state >> 33) as f64 / (1u64 << 31) as f64
    };
    let (mut less, mut same) = (0, 0);
    for case in 0..90 {
        let insert = unit() < 0.5;
        let r = if insert { 1.5 } else { R };
        let size = 0.02 * 50.0_f64.powf(unit());
        // From the mouth side down: the past wall, the mouth, the bore.
        let mut mouth = match (unit() * 3.0) as usize {
            0 => vec![(r + size * unit(), MOUTH + size), (r, MOUTH)],
            1 => round(r, MOUTH, size, [28.0, 45.0, 90.0][(unit() * 3.0) as usize], 1 + (unit() * 9.0) as usize),
            _ => vec![(r + 0.1 * unit(), MOUTH), (r, MOUTH)],
        };
        let (w, z) = mouth[0];
        let (w, high) = (w + if unit() < 0.5 { 0.0 } else { 0.1 * unit() }, 0.3 + 6.0 * unit());
        let lean = (0.5 * 20.0_f64.powf(unit())).to_radians().tan();
        let mut up = rings((w + high * lean, z + high), (w, z), 1 + (unit() * 6.0) as usize);
        let two = unit() < 0.3;
        let mut faces = if two {
            let mut faces = body(&[(r, MOUTH), (r, 8.0)]);
            up.extend(mouth.into_iter().filter(|p| p.1 > z - 1e-9 || p.0 < w));
            up.dedup();
            faces.extend(body(&up));
            faces
        } else {
            up.append(&mut mouth);
            up.dedup();
            up.push((r, 8.0 + 11.0 * unit()));
            up.push((r, 8.0));
            body(&up)
        };
        let grid = [0.0, 0.0, 0.001, 0.01][(unit() * 4.0) as usize];
        if grid > 0.0 {
            faces = rounded(&faces, grid);
        }
        let low = [0.0, 0.0, 0.05, 0.15, 1.0, 2.0][(unit() * 6.0) as usize];
        for (exit, floor) in [(Some(8.0), None), (Some(9.0), None), (None, Some(10.0))] {
            let b = if insert { sti(MOUTH - low, exit, floor) } else { m3(MOUTH - low, exit, floor) };
            for (i, (new, old)) in new_grants(&faces, &b).into_iter().zip(old_grants(&faces, &b)).enumerate() {
                let wider = new.is_some_and(|n| old.is_none_or(|o| n > o + 1e-9));
                assert!(!wider, "case {case}, {b:?}, facet {:?}: {new:?}, before {old:?}", faces[i]);
                if new == old { same += 1 } else { less += 1 }
            }
        }
    }
    assert!(same > 20_000 && less > 2_000, "the judge is not idle: {same} the same, {less} narrower");

    // The wall of an insert bore with a draft, from the nominal circle to past the minor
    // one: a facet can stand on the band of the one with a corner and of the other whole.
    let mut split = 0;
    for case in 0..60 {
        // The last kind is a plain bore.
        let (nominal, minor, major) = [(1.5, 1.5648, 1.8354), (4.0, 4.135, 4.812), (R, R, 1.52065)][case % 3];
        let low = nominal - 0.01 + unit() * (minor - nominal);
        let (wide, high) = (low + 0.14 * unit(), MOUTH + 5.0 * unit());
        let (top, foot) = if unit() < 0.7 { (wide, low) } else { (low, wide) };
        // One slope, or a slope between two straight parts that crosses the entry or the exit.
        let mut wall = rings((top, high), (foot, 8.0), 1 + (unit() * 4.0) as usize);
        if unit() < 0.5 {
            let at = if unit() < 0.5 { 16.0 } else { 9.0 };
            wall = vec![(top, 30.0), (top, at + 4.5), (foot, at), (foot, 0.0)];
        }
        let mut faces = body(&wall);
        let grid = [0.0, 0.0, 0.001, 0.01][(unit() * 4.0) as usize];
        if grid > 0.0 {
            faces = rounded(&faces, grid);
        }
        let low_entry = 11.0 + 8.0 * unit();
        for (entry, exit, floor) in [(MOUTH, Some(8.0), None), (MOUTH, Some(12.0), None), (MOUTH, None, Some(10.0)), (low_entry, Some(8.0), None), (low_entry, None, Some(10.0))] {
            let b = ThreadBore { minor, major, insert: (nominal < minor).then_some(nominal), ..m3(entry, exit, floor) };
            for (i, (new, old)) in new_grants(&faces, &b).into_iter().zip(old_grants(&faces, &b)).enumerate() {
                let wider = new.is_some_and(|n| old.is_none_or(|o| n > o + 1e-9));
                assert!(!wider, "drafted bore {case},{b:?}, facet {:?}: {new:?}, before {old:?}", faces[i]);
                split += usize::from(b.wall_probe(&faces[i], nominal).is_some_and(|w| !w.1) && b.wall_probe(&faces[i], minor).is_some_and(|w| w.1));
            }
        }
    }
    assert!(split > 500, "the walls stand between the two circles: {split}");
}

/// Pre-read 1A: a drafted wall over a round at the mouth of an M3 hole. It touches the
/// round, and it is joined to the wall of the thread over no wall facet.
#[test]
fn a_drafted_wall_over_a_round_is_refused() {
    let round: Vec<(f64, f64)> = [28.0_f64, 27.0, 10.0, 0.0].into_iter().map(f64::to_radians).map(|a| (R + 0.72 * (1.0 - a.cos()), MOUTH + 0.72 * a.sin())).collect();
    let mut upper = vec![(2.0, 32.0), (2.0, 20.988), (1.349, 20.988)];
    upper.extend(&round);
    upper.push((R, 0.0));
    let mut alone = round;
    alone.push((R, 0.0));
    for b in both_kinds(MOUTH, 8.0) {
        for (z, flute) in [(20.1, 0.5), (16.0, 15.0)] {
            assert!(!turn(&body(&upper), &[b], z, flute).is_empty(), "tip {z}, {b:?}");
            assert_eq!(turn(&body(&alone), &[b], z, flute), Vec::new(), "the round alone, tip {z}, {b:?}");
        }
    }
}

/// Pre-read 1B: a wall over the mouth of an insert bore that is off the band of the
/// nominal circle and on the band of the minor one. It is a wall, and no mouth face.
#[test]
fn a_facet_of_an_insert_bore_has_one_reading() {
    for (r, z) in [(1.62, 22.8), (1.66, 24.5)] {
        let faces = body(&[(2.0, 32.0), (2.0, z), (r, z), (1.54, 20.04), (1.5, MOUTH), (1.5, 8.0)]);
        for b in [sti(MOUTH, Some(8.0), None), sti(MOUTH, None, Some(8.0))] {
            let map = wall_facets(&faces, &[b]);
            for (i, t) in faces.iter().enumerate() {
                assert!(b.vertical_wall_reach(t).is_none() || b.mouth_reach(t).is_none(), "{t:?}");
                assert!(heights(t) != (20.04, z) || !map.contains_key(&i) && b.reach(t).is_none(), "{t:?}");
            }
        }
    }
}

/// A wall over a low entry that leaves the band of the nominal circle outside the minor
/// one. It is read on the minor circle, and its grant ends at the declared major circle.
#[test]
fn an_insert_bore_is_granted_nothing_past_its_declared_major_circle() {
    let faces = body(&[(1.62, MOUTH), (1.595, 18.0), (1.5, 12.0), (1.5, 8.0)]);
    for b in [sti(18.0, Some(8.0), None), sti(18.0, None, Some(12.0))] {
        let grants = new_grants(&faces, &b);
        let over = |t: &Triangle| heights(t) == (18.0, MOUTH) && b.vertical_wall_reach(t).is_some();
        assert!(faces.iter().zip(&grants).any(|(t, g)| over(t) && g.is_some()), "the wall over the entry is the bore's, {b:?}");
        for (t, grant) in faces.iter().zip(grants) {
            assert!(grant.is_none_or(|g| g <= b.minor + 1e-9), "{t:?}: {grant:?}, {b:?}");
        }
    }
}

/// Closed by the same two rules: a cone over a small chamfer, and the underside of a
/// second body on the mouth of a low entry.
#[test]
fn a_cone_over_a_chamfer_and_an_underside_over_a_low_entry_are_refused() {
    let cone = body(&[(1.974, 26.04), (1.29, 20.04), (R, MOUTH), (R, 0.0)]);
    let mut under = body(&[(R, MOUTH), (R, 0.0)]);
    under.extend(body(&[(R + 0.75, 20.75), (R, MOUTH)]));
    for b in both_kinds(18.0, 8.0) {
        for (faces, what) in [(&cone, "cone"), (&under, "underside")] {
            assert!(!turn(faces, &[b], 17.5, 15.0).is_empty(), "{what}, {b:?}");
        }
    }
}

/// A round higher than the thread is deep that ends in the top face at 28 degrees, and
/// a straight cone of that height and width, in one ring and in many.
#[test]
fn a_round_that_ends_in_the_top_face_is_proved_by_its_circle() {
    for n in [1, 2, 5, 12] {
        let mut arc = round(R, 19.0, 0.8, 28.0, n);
        let mut cone = rings(arc[0], (R, 19.0), n);
        arc.push((R, 0.0));
        cone.push((R, 0.0));
        for b in both_kinds(18.0, 8.0) {
            assert_eq!(turn(&body(&arc), &[b], 18.8, 0.5).is_empty(), n > 1, "round, {n} rings, {b:?}");
            assert!(!turn(&body(&cone), &[b], 18.8, 0.5).is_empty(), "cone, {n} rings, {b:?}");
        }
    }
}

/// A long cone over a small round: the one ring between its two ends is near the foot,
/// and it says nothing about the cone. And a drafted wall that is no higher than the
/// thread is deep: it is a wall that the crests stand in, and no edge break. (At the
/// declared entry itself a cone in one ring is the open case of #10288.)
#[test]
fn a_long_cone_over_a_small_round_and_a_low_drafted_wall_are_refused() {
    for (high, lean) in [(0.26, 4.0_f64), (0.25, 2.5), (2.0, 2.5), (12.0, 2.5), (12.0, 1.9)] {
        for rho in [0.0, 0.096, 0.185] {
            let mut cone = if rho > 0.0 { round(R, MOUTH, rho, 28.0, 3) } else { vec![(R, MOUTH)] };
            cone.insert(0, (cone[0].0 + high * lean.to_radians().tan(), cone[0].1 + high));
            cone.push((R, 0.0));
            for b in both_kinds(MOUTH - 1.0, 8.0) {
                assert!(!turn(&body(&cone), &[b], MOUTH - 0.2, 0.5).is_empty(), "cone {high} high, round {rho}, {b:?}");
            }
        }
    }
}

/// Pre-read 2: the width of a round was that of one corner of its top ring, the first one
/// of a hash set. So one file had two answers, and a record off the centre by less than the
/// allowance was refused.
#[test]
fn a_round_has_one_answer_in_each_run_and_off_the_centre_too() {
    let mut profile = round(R, 19.0, 0.8, 28.0, 5);
    profile.push((R, 0.0));
    let faces = body(&profile);
    for (off, grid) in [(0.0, 0.01), (0.005, 0.0), (0.005, 0.001)] {
        let faces = if grid > 0.0 { rounded(&faces, grid) } else { faces.clone() };
        for top in [19.0, 18.0] {
            for b in both_kinds(top, 8.0) {
                let b = ThreadBore { xy: Point2::new(off, 0.0), ..b };
                for run in 0..6 {
                    let refused = faces.iter().zip(new_grants(&faces, &b)).filter(|(t, grant)| {
                        let (lo, hi) = heights(t);
                        lo >= 19.0 - 1e-9 && hi > lo && b.plan_nearest(t) < R + 0.05 && grant.is_none()
                    }).count();
                    assert_eq!(refused, 0, "off {off}, grid {grid}, run {run}, {b:?}");
                }
            }
        }
    }
}

/// A small round that ends in the top face before it is flat, and the slivers of a mesh
/// with two or three decimals, which can stand upright or look down by chance.
#[test]
fn a_small_round_in_a_rounded_mesh_is_the_mouth() {
    for (rho, full, n) in [(0.39, 28.0, 11), (0.15, 28.0, 12), (0.047, 90.0, 6), (0.04, 28.0, 9), (0.18, 45.0, 12)] {
        let mut profile = round(R, 19.0, rho, full, n);
        profile.push((R, 0.0));
        for grid in [0.001, 0.01] {
            let faces = rounded(&body(&profile), grid);
            for top in [19.0, 18.0] {
                // A through record has no grant for a loose sliver 0.1 mm over its entry, before #10167 neither.
                let through = 19.0 + rho * full.to_radians().sin() < top + 0.1;
                for b in both_kinds(top, 8.0).into_iter().filter(|b| through || b.exit.is_none()) {
                    for (z, flute) in [(17.0, 15.0), (18.8, 0.5)] {
                        assert_eq!(turn(&faces, &[b], z, flute), Vec::new(), "round {rho}, {full} degrees, {n} rings, grid {grid}, entry {top}, tip {z}, {b:?}");
                    }
                }
            }
        }
    }
}

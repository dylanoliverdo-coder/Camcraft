//! The shared path readers of the wall-arc suites (`wall_arc_entry.rs`,
//! `wall_arc_ring.rs`): the arc-entry chord fans, the approach tokens,
//! the travel directions and the level transitions of a toolpath.
//!
//! Provenance: our own test helpers over the CL move list (M11.1).

#![allow(dead_code)] // each test binary uses part of the surface

use camcraft_app::cl::{Move, MoveKind, Toolpath};

/// An arc entry's chord: a feed that descends while it moves in XY.
pub fn is_chord(m: &Move) -> bool {
    m.kind == MoveKind::Feed && m.to.z < m.from.z && (m.to.x - m.from.x).hypot(m.to.y - m.from.y) > 1e-9
}

/// The arc entries: (index of the first chord, index past the last).
pub fn fans(t: &Toolpath) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < t.moves.len() {
        if is_chord(&t.moves[i]) {
            let s = i;
            while i < t.moves.len() && is_chord(&t.moves[i]) {
                i += 1;
            }
            out.push((s, i));
        } else {
            i += 1;
        }
    }
    out
}

/// A readable token per move: kind and what it does to Z.
pub fn token(m: &Move) -> &'static str {
    let xy = (m.to.x - m.from.x).hypot(m.to.y - m.from.y) > 1e-9;
    match (m.kind, m.to.z.total_cmp(&m.from.z), xy) {
        (MoveKind::Rapid, std::cmp::Ordering::Greater, _) => "rapid-up",
        (MoveKind::Rapid, std::cmp::Ordering::Less, false) => "rapid-down",
        (MoveKind::Rapid, _, _) => "rapid-across",
        (MoveKind::Plunge, _, _) => "plunge",
        (MoveKind::Feed, std::cmp::Ordering::Less, true) => "arc-chord",
        (MoveKind::Feed, std::cmp::Ordering::Equal, _) => "feed",
        (MoveKind::Feed, _, _) => "feed-z",
    }
}

/// The moves that carry the tool from the last planar cut before `at`
/// to the first chord at `at`, as tokens.
pub fn approach(t: &Toolpath, at: usize) -> Vec<&'static str> {
    let mut s = at;
    while s > 0 && !(t.moves[s - 1].kind == MoveKind::Feed && t.moves[s - 1].from.z == t.moves[s - 1].to.z) {
        s -= 1;
    }
    t.moves[s..at].iter().map(token).collect()
}

fn unit(x: f64, y: f64) -> (f64, f64) {
    let n = x.hypot(y);
    (x / n, y / n)
}

/// XY travel direction of `m` at its start (a line's chord, an arc's
/// tangent) and at its end.
pub fn dir_at(m: &Move, start: bool) -> (f64, f64) {
    match m.arc {
        None => unit(m.to.x - m.from.x, m.to.y - m.from.y),
        Some(a) => {
            let p = if start { m.from } else { m.to };
            let (rx, ry) = (p.x - a.center.x, p.y - a.center.y);
            if a.ccw { unit(-ry, rx) } else { unit(ry, -rx) }
        }
    }
}

pub fn dot(a: (f64, f64), b: (f64, f64)) -> f64 {
    a.0 * b.0 + a.1 * b.1
}

/// Level transitions in path order: for each change of planar-feed
/// level, (level above, level below, the moves strictly between the
/// last planar feed above and the first planar feed below).
pub fn transitions(t: &Toolpath) -> Vec<(f64, f64, Vec<Move>)> {
    let planar = |m: &Move| m.kind == MoveKind::Feed && m.from.z == m.to.z;
    let mut out = Vec::new();
    let mut last: Option<usize> = None;
    for (i, m) in t.moves.iter().enumerate() {
        if !planar(m) {
            continue;
        }
        if let Some(j) = last
            && t.moves[j].to.z != m.to.z
        {
            out.push((t.moves[j].to.z, m.to.z, t.moves[j + 1..i].to_vec()));
        }
        last = Some(i);
    }
    out
}

//! The pairing and closure reads of the Rotary Flow band (#6076):
//! where a closed side chain's walk must start so the two picked
//! boundaries pair VERTEX to VERTEX - any pick order, any winding -
//! and how many turns a guide chain winds about the axis, the read
//! the app asks to claim a full wrap. These laws stand apart from
//! `rotary_flow_unwrap`: its subject is the unwrap itself, its file
//! was past 400 lines with them added, and pairing a SET of picked
//! chains is its own seam. Provenance: our own design notes
//! (`docs/decisions/6076-side-chains.md`) over the 4-axis flow
//! behaviour of #2804; the winding law re-applied below is the
//! kernel's own (#2829).

use super::axis::Axis;
use super::retip::radial_at;
use super::rotary_flow_unwrap::{
    basis, opposite_sense, unwrap, unwrap_near, Basis, TAU, Unwrapped,
};
use crate::geometry::Point3;

/// Does the walkable chain CLOSE on itself - a ring whose first and
/// last world point are one vertex under the corner dust (#6076)? A
/// one-turn HELIX winds the same azimuth span but its ends stand at
/// different axial stations; only a physically closed loop may be
/// re-anchored for pairing.
pub(super) fn closed_ring(pts: &[Point3], eps2: f64) -> bool {
    match (pts.first(), pts.last()) {
        (Some(f), Some(l)) => {
            let d = *f - *l;
            d.dot(d) <= eps2
        }
        _ => false,
    }
}

/// Where to walk a closed chain so its vertices PAIR with the closed
/// chain before it (#6076, review of the side-chain grouping): a
/// closed side's start vertex is the pick order's accident - the
/// maintainer clicks the end loop in any order. A closed pair matched
/// place to place then winds against itself: the band reads wide, its
/// passes skew, and on a shaped end they drift past the rim, where
/// the flow station refuses with "the band is narrower than the
/// tool" though the tool fits. The law the module already owns
/// ("the branch the second chain started on is arbitrary"): re-anchor
/// the second chain's walk at ITS OWN vertex standing nearest the
/// first chain's start azimuth, so the matched places pair
/// vertex-for-vertex and `align_pair`'s whole-turn shift then reads
/// the band's true width. 0 means the walk already starts paired -
/// byte for byte, the shipped digest pins' own read. The read works
/// on the world points, never track indices: `normalize_set` may have
/// walked the track the other way, and the chain's own winding is the
/// mesh's read. Ties go to the first vertex: deterministic.
pub(super) fn pair_rotation(
    a_start_th: f64,
    ax: &Axis,
    b: &Basis,
    pts: &[Point3],
) -> usize {
    let n = pts.len().saturating_sub(1);
    if n < 2 {
        return 0;
    }
    let mut best = (f64::INFINITY, 0usize);
    for (j, q) in pts.iter().take(n).enumerate() {
        let d = *q - ax.origin;
        let s = d.dot(ax.dir);
        let w = d - Point3::new(ax.dir.x * s, ax.dir.y * s, ax.dir.z * s);
        if w.dot(w) <= 1e-24 {
            continue;
        }
        let raw = w.dot(b.e2).atan2(w.dot(b.e1));
        let x = (raw - a_start_th) / TAU;
        let d = (x - x.round()).abs();
        if d < best.0 - 1e-12 {
            best = (d, j);
        }
    }
    best.1
}

/// `b`'s chain points walked from vertex `j`, closed as before: the
/// duplicate closing point returns the ring's first vertex, so the
/// unwrap carries the closing span like any other (#3630's law).
pub(super) fn rotated_closed(pts: &[Point3], j: usize) -> Vec<Point3> {
    let n = pts.len();
    if j == 0 || j + 1 >= n {
        return pts.to_vec();
    }
    let mut out = pts[j..n - 1].to_vec();
    out.extend_from_slice(&pts[..=j]);
    out
}

/// Band `k`'s second boundary as the band loop cuts it (#6076, the
/// oval part's tool-no-fit): the next track, re-anchored vertex to
/// vertex when both picked chains are closed rings
/// ([`reanchor_pair`]). The single-chain lap keeps its own second
/// boundary - the made-up lap, where `clean` has no entry to index.
/// The band loop's whole #6076 wiring is this one call, so
/// `rotary_flow.rs` stays at main's length (AGENTS.md 400-line files).
#[allow(clippy::too_many_arguments)] // the pairing needs both chains, both unwrapped reads, the frame and the notes
pub(super) fn second_boundary(
    lap: bool,
    k: usize,
    tracks: &[Unwrapped],
    clean: &[Vec<Point3>],
    ax: &Axis,
    basis: &Basis,
    eps2: f64,
    notes: &mut Vec<String>,
) -> Unwrapped {
    let mut b = tracks[k + 1].clone();
    if !lap {
        reanchor_pair(k, &tracks[k], &mut b, &clean[k], &clean[k + 1], ax, basis, eps2, notes);
    }
    b
}

/// Pair two band boundaries. When BOTH picked chains are closed
/// rings, re-anchor the second chain's walk at its own vertex
/// standing nearest the first chain's start azimuth (the law and its
/// why stand with `pair_rotation`), re-read the unwrap from there,
/// and re-apply the shipped winding law: the re-anchor re-reads the
/// CHAIN, whose winding the mesh chose, while the #2829
/// normalization chose the TRACK's - a pair must wind the same way
/// either way. When the walk moved, `b` is the re-anchored read and
/// `notes` gains the sentence naming the pair by guide-chain number.
/// Otherwise `b` stays byte for byte the shipped pick: an open
/// chain's start is its own endpoint, and an already-paired walk
/// (`j = 0`) is the digest pins' own read. The single-chain lap case
/// stays with [`second_boundary`]: its second boundary is the made-up
/// lap and `clean` has no entry to index.
#[allow(clippy::too_many_arguments)] // the pairing needs both chains, both unwrapped reads, the frame and the notes
fn reanchor_pair(
    k: usize,
    a: &Unwrapped,
    b: &mut Unwrapped,
    th_a: &[Point3],
    th_b: &[Point3],
    ax: &Axis,
    basis: &Basis,
    eps2: f64,
    notes: &mut Vec<String>,
) {
    if !(closed_ring(th_a, eps2) && closed_ring(th_b, eps2)) {
        return;
    }
    let j = pair_rotation(a.th[0], ax, basis, th_b);
    if j == 0 {
        return;
    }
    let mut rb = unwrap(ax, basis, &rotated_closed(th_b, j));
    if opposite_sense(a, &rb) {
        rb.reverse();
    }
    *b = rb;
    notes.push(format!(
        "Rotary Flow: guide chain {} winds from the vertex nearest guide chain \
         {}'s start - a closed side pairs vertex to vertex, not pick to pick",
        k + 2,
        k + 1,
    ));
}

/// One guide chain's winding about the stated axis, in TURNS (#6076):
/// the unwrap's own azimuth span, read end to end over one turn - the
/// same unwinding the band cut walks, so a closure read and the
/// machined band can never disagree. A side that closes about the
/// axis winds a whole number of turns: a closed ring reads exactly
/// one, a helical edge that runs one pitch reads one, and a partial
/// arc reads its own fraction. `None` when the chain cannot be
/// unwrapped here - a non-finite point, a point on the axis line, or
/// no points at all; the kernel's own generation refusals name each
/// of those at its own vertex, so this read never guesses past one.
pub fn side_turns(ch: &[Point3], ax: &Axis) -> Option<f64> {
    if ch.is_empty() || ch.iter().any(|q| !q.is_finite()) {
        return None;
    }
    let b = basis(ax).ok()?;
    // The unwrap module's own law: the track is CONTINUOUS, each
    // point unwound against the PREVIOUS one (`unwrap_near`'s
    // parameter is `prev`). Unwinding against the FIRST azimuth is
    // not that law: it folds every point into a half turn of the
    // start, so a side that winds 0.7 turns reads -0.30 and a closed
    // one-turn side reads 0.00 - the closure note then misnames a
    // closing side as not closing (#6076, the tolerance pin that
    // caught it).
    let mut first: Option<f64> = None;
    let mut prev: Option<f64> = None;
    let mut last = 0.0f64;
    for q in ch {
        radial_at(ax, *q)?;
        let d = *q - ax.origin;
        let s = d.dot(ax.dir);
        let w = d - Point3::new(ax.dir.x * s, ax.dir.y * s, ax.dir.z * s);
        let raw = w.dot(b.e2).atan2(w.dot(b.e1));
        let t = prev.map_or(raw, |p| unwrap_near(raw, p));
        first.get_or_insert(t);
        prev = Some(t);
        last = t;
    }
    Some((last - first.unwrap_or(0.0)) / TAU)
}

#[cfg(test)]
#[path = "rotary_flow_pair_tests.rs"]
mod tests;

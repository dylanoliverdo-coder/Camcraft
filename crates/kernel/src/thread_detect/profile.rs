//! The measurement of one thread candidate (#6374 S2, plan 6.3 steps 3-10):
//! lead agreement, hand, starts, the crest, root and flank widths from the
//! chain phases, the included flank angle, the turns, the diameters and the
//! extent. Provenance: the ISO 68-1 basic profile (a root flat, a flank, a
//! crest flat, a flank in each pitch) and the circular helix.

use std::collections::BTreeSet;
use std::f64::consts::TAU;

use super::candidates::{Group, face_points, radius_at};
use super::chains::{self, Chain, LineFit};
use super::vec3::{frame, radial};
use super::{
    CLUSTER_SPREAD_MM, FIT_RESIDUAL_MM, FLANK_DEG, FLANK_TOL_DEG, FaceKind, Hand, HelixFit,
    LEAD_AGREE_MM, MIN_TURNS, MeshIndex, PHASE_TOL_MM, RADIUS_TOL_MM, ThreadCause, ThreadFind,
    ThreadInput, ends,
};

/// The mean radius of a cluster at axial position `s`.
fn cluster_radius(input: &ThreadInput<'_>, g: &Group, faces: &[u32], s: f64) -> f64 {
    let r: Vec<f64> = faces
        .iter()
        .filter_map(|&f| input.faces.get(f as usize).and_then(|k| radius_at(k, g.origin, g.dir, s)))
        .collect();
    if r.is_empty() { 0.0 } else { r.iter().sum::<f64>() / r.len() as f64 }
}

pub(crate) fn measure(input: &ThreadInput<'_>, mesh: &MeshIndex, g: &Group) -> ThreadFind {
    let mut causes = BTreeSet::new();
    // A cone crest or root, or a cluster whose faces disagree, is a taper.
    let cone = |f: &u32| matches!(input.faces.get(*f as usize), Some(FaceKind::Cone { .. }));
    let spread = |faces: &[u32]| {
        let r: Vec<f64> = faces
            .iter()
            .filter_map(|&f| input.faces.get(f as usize).and_then(|k| radius_at(k, g.origin, g.dir, 0.0)))
            .collect();
        r.iter().cloned().fold(f64::NEG_INFINITY, f64::max) - r.iter().cloned().fold(f64::INFINITY, f64::min)
    };
    if g.lo.iter().chain(g.hi.iter()).any(cone)
        || spread(&g.lo) > CLUSTER_SPREAD_MM
        || spread(&g.hi) > CLUSTER_SPREAD_MM
    {
        causes.insert(ThreadCause::Tapered);
    }
    // The extent: every vertex of the thread faces.
    let (mut bottom, mut top) = (f64::INFINITY, f64::NEG_INFINITY);
    for &f in g.lo.iter().chain(g.hi.iter()).chain(g.flanks.iter()) {
        for p in face_points(input, mesh, f) {
            let s = radial(p, g.origin, g.dir).1;
            bottom = bottom.min(s);
            top = top.max(s);
        }
    }
    if bottom.is_nan() || top.is_nan() || bottom > top {
        (bottom, top) = (0.0, 0.0);
    }
    let major = 2.0 * cluster_radius(input, g, &g.hi, bottom).max(cluster_radius(input, g, &g.hi, top));
    let minor = 2.0 * cluster_radius(input, g, &g.lo, bottom).min(cluster_radius(input, g, &g.lo, top));
    let helix = match chains::collect(input, mesh, g) {
        Some(found) => helix_of(input, g, &found, &mut causes),
        None => {
            causes.insert(ThreadCause::ProfileUnread);
            None
        }
    };
    let (ends, end_faces) = ends::classify(input, mesh, g, bottom, top, minor / 2.0);
    if ends.contains(&super::EndKind::General) {
        causes.insert(ThreadCause::EndNotBuildable);
    }
    let open = |e: &super::EndKind| matches!(e, super::EndKind::Open | super::EndKind::Chamfer);
    let mut thread_faces: Vec<u32> = g.lo.iter().chain(g.hi.iter()).chain(g.flanks.iter()).copied().collect();
    thread_faces.sort_unstable();
    thread_faces.dedup();
    ThreadFind {
        axis_origin: g.origin,
        axis_dir: g.dir,
        major_mm: major,
        minor_mm: minor,
        bottom,
        top,
        ends,
        through: ends.iter().all(open),
        helix,
        causes: causes.into_iter().collect(),
        thread_faces,
        end_faces,
    }
}

/// Phases grouped on a circle of length `period`: `(centre, hi, members)`.
/// `None` when one group holds root and crest phases.
fn group_phases(items: &[(f64, bool)], period: f64) -> Option<Vec<(f64, bool, usize)>> {
    let mut sorted: Vec<(f64, bool)> = items.iter().map(|&(p, h)| (p.rem_euclid(period), h)).collect();
    sorted.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut groups: Vec<Vec<(f64, bool)>> = Vec::new();
    for it in sorted {
        match groups.last_mut() {
            Some(gr) if gr.last().is_some_and(|l| it.0 - l.0 <= PHASE_TOL_MM) => gr.push(it),
            _ => groups.push(vec![it]),
        }
    }
    // The last group can wrap onto the first.
    if groups.len() > 1 {
        let first = groups[0].first().map(|x| x.0).unwrap_or(0.0);
        let last = groups[groups.len() - 1].last().map(|x| x.0).unwrap_or(0.0);
        if first + period - last <= PHASE_TOL_MM {
            let head = groups.remove(0);
            if let Some(tail) = groups.last_mut() {
                tail.extend(head.into_iter().map(|(p, h)| (p + period, h)));
            }
        }
    }
    let mut out = Vec::with_capacity(groups.len());
    for gr in groups {
        let hi = gr.first().map(|x| x.1).unwrap_or(false);
        if gr.iter().any(|x| x.1 != hi) {
            return None;
        }
        let centre = gr.iter().map(|x| x.0).sum::<f64>() / gr.len() as f64;
        out.push((centre.rem_euclid(period), hi, gr.len()));
    }
    out.sort_by(|a, b| a.0.total_cmp(&b.0));
    Some(out)
}

fn helix_of(
    input: &ThreadInput<'_>,
    g: &Group,
    found: &[Chain],
    causes: &mut BTreeSet<ThreadCause>,
) -> Option<HelixFit> {
    let (e1, e2) = frame(g.dir);
    let mut fits: Vec<(bool, LineFit)> = Vec::new();
    let mut unfit = 0usize;
    for c in found {
        let samples = chains::samples(input, c, g, e1, e2);
        // The chain vertices lie on their crest or root radius, or it is a taper.
        let faces = if c.hi { &g.hi } else { &g.lo };
        if samples.iter().any(|&(_, s, r)| (r - cluster_radius(input, g, faces, s)).abs() > RADIUS_TOL_MM) {
            causes.insert(ThreadCause::Tapered);
        }
        match chains::fit(&samples) {
            Some(f) => fits.push((c.hi, f)),
            None => unfit += 1,
        }
    }
    if fits.is_empty() {
        causes.insert(ThreadCause::ProfileUnread);
        return None;
    }
    let right = fits.iter().all(|f| f.1.k > 0.0);
    if !right && !fits.iter().all(|f| f.1.k < 0.0) {
        causes.insert(ThreadCause::PitchNotConstant);
        return None;
    }
    let leads: Vec<f64> = fits.iter().map(|f| TAU * f.1.k.abs()).collect();
    let (lmin, lmax) = leads.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), &l| (a.min(l), b.max(l)));
    let lead = leads.iter().sum::<f64>() / leads.len() as f64;
    let max_residual = fits.iter().map(|f| f.1.max_residual).fold(0.0, f64::max);
    if lmax - lmin > LEAD_AGREE_MM || max_residual > FIT_RESIDUAL_MM {
        causes.insert(ThreadCause::PitchNotConstant);
    }
    let turns = fits.iter().map(|f| f.1.span).fold(f64::INFINITY, f64::min) / TAU;
    if turns < MIN_TURNS {
        causes.insert(ThreadCause::Partial);
    }
    // One phase group per helix edge; a second piece of one edge, or a piece
    // too short to fit, means another feature interrupts the thread.
    let phases: Vec<(f64, bool)> = fits.iter().map(|f| (f.1.s0, f.0)).collect();
    let Some(edges) = group_phases(&phases, lead) else {
        causes.insert(ThreadCause::ProfileUnread);
        return None;
    };
    if unfit > 0 || edges.iter().any(|e| e.2 > 1) {
        causes.insert(ThreadCause::NotFullCircle);
    }
    let roots = edges.iter().filter(|e| e.1).count();
    let crests = edges.len() - roots;
    if roots == 0 || roots % 2 != 0 || roots != crests {
        causes.insert(ThreadCause::ProfileUnread);
        return None;
    }
    let starts = (roots / 2) as u32;
    if starts > 1 {
        causes.insert(ThreadCause::MultiStart);
    }
    let pitch = lead / f64::from(starts);
    // The edges of all starts fall on four phases of one pitch.
    let one: Vec<(f64, bool)> = edges.iter().map(|e| (e.0, e.1)).collect();
    let four = match group_phases(&one, pitch) {
        Some(f) if f.len() == 4 => f,
        _ => {
            causes.insert(ThreadCause::PitchNotConstant);
            return None;
        }
    };
    // Cyclic order root, root, crest, crest.
    let Some(i) = (0..4).find(|&i| four[i].1 && four[(i + 1) % 4].1 && !four[(i + 2) % 4].1 && !four[(i + 3) % 4].1)
    else {
        causes.insert(ThreadCause::ProfileUnread);
        return None;
    };
    let gap = |a: usize, b: usize| (four[b % 4].0 - four[a % 4].0).rem_euclid(pitch);
    let (root_w, flank_a, crest_w, flank_b) = (gap(i, i + 1), gap(i + 1, i + 2), gap(i + 2, i + 3), gap(i + 3, i));
    let depth = (cluster_radius(input, g, &g.hi, 0.0) - cluster_radius(input, g, &g.lo, 0.0)).abs();
    let flank_deg = if depth > 0.0 {
        ((flank_a / depth).atan() + (flank_b / depth).atan()).to_degrees()
    } else {
        180.0
    };
    if (flank_deg - FLANK_DEG).abs() > FLANK_TOL_DEG {
        causes.insert(ThreadCause::FlankAngle);
    }
    Some(HelixFit {
        lead_mm: lead,
        pitch_mm: pitch,
        starts,
        hand: if right { Hand::Right } else { Hand::Left },
        flank_deg,
        root_width_mm: root_w,
        crest_width_mm: crest_w,
        turns,
        max_residual_mm: max_residual,
        chains: fits.len() as u32,
    })
}

#[cfg(test)]
mod tests {
    use super::group_phases;

    #[test]
    fn phases_group_across_the_wrap() {
        let g = group_phases(&[(0.001, true), (1.248, true), (0.5, false)], 1.25).expect("one kind per group");
        assert_eq!(g.len(), 2, "{g:?}");
        assert!(g.iter().any(|x| x.1 && x.2 == 2), "the two root phases meet across 0");
        assert!(group_phases(&[(0.3, true), (0.305, false)], 1.25).is_none(), "a root and a crest in one group");
        let far = group_phases(&[(0.1, true), (0.2, true)], 1.25).expect("two groups");
        assert_eq!(far.len(), 2);
    }
}

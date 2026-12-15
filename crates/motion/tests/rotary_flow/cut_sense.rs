//! Issue #6288, the cut-sense law of Rotary Flow: `climb` makes every
//! cutting pass a climb cut and its clear makes every pass a
//! conventional cut, for the Lift passes and the continuous spiral
//! alike, whatever order the guide chains were picked in.
//!
//! The sense is read off the PROGRAM, never off the kernel's own
//! reading: each pass's ball centres (tip plus pose), the pose itself
//! (the tool axis, tip toward spindle) and the side of the uncut
//! material - the way the passes advance across the band. The spindle
//! turns M3, clockwise seen from the spindle, so its angular velocity
//! is `-axis`; the edge on the uncut side `u` moves along
//! `-axis x u`. Climb (down) milling is the edge at the engagement
//! moving against the tool's travel over the part (with the part's
//! feed under the tool): `(-axis x u) . travel < 0`, which is
//! `det[axis, u, travel] > 0`. The travel is the motion relative to
//! the part - the A turn times the radius plus the axial (X) travel -
//! so the posted A sign and X direction are read through it.
//!
//! Provenance: up/down (conventional/climb) milling as defined in
//! public machining handbooks (cutter rotation against or with the
//! feed at the engagement); the one-way finishing reading by the
//! stepover side is general CAM practice. Our own test composition.

use camcraft_motion::cl::{MoveKind, Toolpath};
use camcraft_motion::geometry::{Point3, Triangle};
use camcraft_motion::multiaxis::{AxisControl, RotaryLinkStyle, rotary_flow};

use crate::fixture::*;

/// A cylinder wall about world Z, `n` quads round, `z0..z1`.
fn cylinder(n: usize, r: f64, z0: f64, z1: f64) -> Vec<Triangle> {
    let mut t = Vec::with_capacity(2 * n);
    for j in 0..n {
        let (t0, t1) = (TAU * j as f64 / n as f64, TAU * (j + 1) as f64 / n as f64);
        let (a0, a1) = (gp(r, t0, z0), gp(r, t1, z0));
        let (b0, b1) = (gp(r, t0, z1), gp(r, t1, z1));
        t.push(Triangle::new(a0, a1, b1));
        t.push(Triangle::new(a0, b1, b0));
    }
    t
}

/// One pass of the program: its cut centres and the pose of each.
struct Pass {
    centers: Vec<Point3>,
    axes: Vec<Point3>,
}

/// The program's passes: a plunge opens one, every feed move below
/// the hop cylinder extends it (the radial retract and the indexes
/// stand above it).
fn passes(path: &Toolpath, r: f64, hop: f64) -> Vec<Pass> {
    let mut out: Vec<Pass> = Vec::new();
    for m in &path.moves {
        let (Some(c), Some(a)) = (center_of(m, r), m.axis) else {
            continue;
        };
        if m.kind == MoveKind::Plunge {
            out.push(Pass {
                centers: Vec::new(),
                axes: Vec::new(),
            });
        }
        if m.kind != MoveKind::Feed && m.kind != MoveKind::Plunge {
            continue;
        }
        if cyl(c).1 > hop - 0.5 {
            continue;
        }
        if let Some(p) = out.last_mut() {
            p.centers.push(c);
            p.axes.push(p3(a[0], a[1], a[2]));
        }
    }
    out.retain(|p| p.centers.len() >= 2);
    out
}

fn centroid(c: &[Point3]) -> Point3 {
    let n = c.len().max(1) as f64;
    let s = c.iter().fold(Point3::ZERO, |s, q| p3(s.x + q.x, s.y + q.y, s.z + q.z));
    p3(s.x / n, s.y / n, s.z / n)
}

/// Each pass's cut sense, `+1` climb and `-1` conventional, as the
/// length-weighted mean of `det[axis, u, travel]` over its moves -
/// normalized, so a clean sense reads near `+-1`. The uncut side `u`
/// is the way the program advances: the next pass's centroid (the
/// last pass: from the previous one), and for a single continuous
/// spiral its own end against its start.
fn senses(path: &Toolpath, r: f64, hop: f64) -> Vec<f64> {
    let ps = passes(path, r, hop);
    let mut out = Vec::new();
    for (k, p) in ps.iter().enumerate() {
        let u = if ps.len() == 1 {
            p.centers[p.centers.len() - 1] - p.centers[0]
        } else if k + 1 < ps.len() {
            centroid(&ps[k + 1].centers) - centroid(&p.centers)
        } else {
            centroid(&p.centers) - centroid(&ps[k - 1].centers)
        };
        let ul = u.dot(u).sqrt();
        let (mut s, mut len) = (0.0, 0.0);
        for i in 0..p.centers.len() - 1 {
            let t = p.centers[i + 1] - p.centers[i];
            let tl = t.dot(t).sqrt();
            // The tool axis in the pass's plane of motion: the part of
            // `u` along it is no side at all, the det drops it.
            s += p.axes[i].dot(u.cross(t)) / ul;
            len += tl;
        }
        out.push(s / len);
    }
    out
}

fn assert_sense(path: &Toolpath, r: f64, hop: f64, climb: bool, what: &str) {
    let got = senses(path, r, hop);
    assert!(!got.is_empty(), "{what}: the program cut no pass: {:?}", path.notes);
    for (k, s) in got.iter().enumerate() {
        let ok = if climb { *s > 0.5 } else { *s < -0.5 };
        assert!(
            ok,
            "{what}: pass {} cuts {} (sense {s:.3}) with climb {climb}",
            k + 1,
            if *s > 0.0 { "climb" } else { "conventional" }
        );
    }
}

/// The ring band of the spiral suite: two closed rings at stations 0
/// and 20 on an R 10 cylinder.
fn ring_band() -> (Vec<Triangle>, Vec<Vec<Point3>>) {
    (
        cylinder(180, 10.0, 0.0, 20.0),
        vec![ring(180, 10.0, 0.0), ring(180, 10.0, 20.0)],
    )
}

/// The pick variants: as picked, the order reversed, and every chain
/// walked backwards - the sense must not move with any of them.
fn picks(chains: &[Vec<Point3>]) -> Vec<(&'static str, Vec<Vec<Point3>>)> {
    let fwd = chains.to_vec();
    let mut order = chains.to_vec();
    order.reverse();
    let walked: Vec<Vec<Point3>> = chains
        .iter()
        .map(|c| c.iter().rev().copied().collect())
        .collect();
    vec![("as picked", fwd), ("order reversed", order), ("chains walked back", walked)]
}

#[test]
fn lift_passes_cut_the_sense_climb_states_for_every_pick_order() {
    let (facets, chains) = ring_band();
    let tool = ball(6.0);
    for climb in [true, false] {
        for (how, ch) in picks(&chains) {
            let mut q = params(&tool, Some(2.0));
            q.clearance = 20.0;
            q.climb = climb;
            let path = rotary_flow(&ch, &facets, &stated_axis(), &q, &AxisControl::default())
                .unwrap();
            assert_sense(&path, 3.0, 20.0, climb, &format!("Lift ring band, {how}"));
        }
    }
}

#[test]
fn lift_passes_on_the_helical_groove_cut_the_sense_climb_states() {
    // The helical travel: each pass winds three turns AND advances
    // 36 mm along the axis - the X travel is in the reading.
    let facets = groove(N_CIRC, TURNS, 0.0);
    let chains = root_pair(N_CIRC, TURNS, 0.0);
    let tool = ball(2.0);
    for climb in [true, false] {
        for (how, ch) in picks(&chains) {
            let mut q = params(&tool, Some(0.9));
            q.climb = climb;
            let path = rotary_flow(&ch, &facets, &stated_axis(), &q, &AxisControl::default())
                .unwrap();
            assert_sense(&path, 1.0, 14.0, climb, &format!("Lift groove, {how}"));
        }
    }
}

#[test]
fn the_continuous_spiral_cuts_the_sense_climb_states_for_every_pick_order() {
    let (facets, chains) = ring_band();
    let tool = ball(6.0);
    for climb in [true, false] {
        for (how, ch) in picks(&chains) {
            let mut q = params(&tool, Some(2.0));
            q.clearance = 20.0;
            q.climb = climb;
            q.link_style = RotaryLinkStyle::Spiral;
            let path = rotary_flow(&ch, &facets, &stated_axis(), &q, &AxisControl::default())
                .unwrap();
            assert!(
                path.notes.iter().any(|n| n.contains("one continuous spiral")),
                "Spiral ring band, {how}: not one spiral: {:?}",
                path.notes
            );
            no_gouge(&path, &facets, 3.0);
            assert_sense(&path, 3.0, 20.0, climb, &format!("Spiral ring band, {how}"));
        }
    }
}

#[test]
fn spiral_lap_passes_cut_the_sense_climb_states() {
    // The lap+link ramp keeps the tool in the cut between passes: the
    // ramp rides from one pass's end to the next one's start, so the
    // passes must all walk one way - the way the sense asks.
    let (facets, chains) = ring_band();
    let tool = ball(6.0);
    for climb in [true, false] {
        for (how, ch) in picks(&chains) {
            let mut q = params(&tool, Some(2.0));
            q.clearance = 20.0;
            q.climb = climb;
            q.link_style = RotaryLinkStyle::SpiralLap;
            let path = rotary_flow(&ch, &facets, &stated_axis(), &q, &AxisControl::default())
                .unwrap();
            no_gouge(&path, &facets, 3.0);
            // One plunge: the ramps carry every pass into the next.
            let plunges = path.moves.iter().filter(|m| m.kind == MoveKind::Plunge).count();
            assert_eq!(plunges, 1, "SpiralLap, {how}: {:?}", path.notes);
            let r = 3.0;
            let centers: Vec<Point3> = path
                .moves
                .iter()
                .filter(|m| m.kind == MoveKind::Feed)
                .filter_map(|m| center_of(m, r))
                .filter(|c| cyl(*c).1 < 19.5)
                .collect();
            // The wind's sign states the travel; the band advances
            // along +v or -v by the pick: read both off the program.
            let w = wound(&centers);
            let adv = centers[centers.len() - 1].z - centers[0].z;
            // det[radial, v-advance, theta-travel] = -sign(adv)*sign(w).
            let s = -(adv.signum() * w.signum());
            assert!(
                if climb { s > 0.0 } else { s < 0.0 },
                "SpiralLap, {how}: wind {w:.2} rad, advance {adv:.2} mm at climb {climb}"
            );
        }
    }
}

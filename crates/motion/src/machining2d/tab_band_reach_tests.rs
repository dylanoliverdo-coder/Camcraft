//! #10140: no kept cut of a ring of a band above reaches the metal of a ring
//! below that stands whole. A ring held whole gives its whole line as a core
//! (#9944, `band_tabs`), and `keep_off` takes away each arc whose cut (walk
//! and leads) comes nearer than a tool diameter less `SLACK` to a core. The
//! held ring's metal is the strip a tool radius each side of its line, so a
//! kept cut a tool diameter off it does not touch it. The probe records, for
//! each ring that `band_fits` fits, the nearest approach of its kept cuts to
//! the lines of the held rings below, after `fit_under` too; the rows of
//! `contour_band_tab_depth` and seeded random steps run the whole-model
//! contour and read it.

use std::cell::RefCell;

use crate::approach::Approach;
use crate::cl::Toolpath;
use crate::geometry::{Point3, Triangle, slice};
use crate::links::{Link, Links};
use crate::machining2d::contour_params::Lead;
use crate::machining2d::face::GenError;
use crate::machining2d::{contour_whole_bodies, contour_whole_bodies_with_avoid};
use crate::machining3d::Entry3D;
use crate::tools::ToolGeom;
use crate::verify::{AvoidItem, AvoidSpec, Cutter};

use super::*;

thread_local! {
    /// The nearest approach of each kept cut to a held line, and where; `None` while no row reads.
    static SEEN: RefCell<Option<Vec<(f64, Point2)>>> = const { RefCell::new(None) };
}

/// Records how near the kept cuts of `ring` come to the rings of `off` that are held whole.
pub(super) fn probe(ring: &Ring, fit: &TabFit, off: &[&TabsBelow], p: &ContourParams, legal: &Legal) {
    SEEN.with(|seen| {
        let mut seen = seen.borrow_mut();
        let Some(seen) = seen.as_mut() else { return };
        let held: Vec<&Vec<Point2>> = off.iter().filter(|t| t.cuts.is_empty() && !t.stands.is_empty()).map(|t| &t.line).collect();
        if held.is_empty() || fit.keeps.is_empty() {
            return;
        }
        for (_, c) in tab_cuts(ring, &fit.keeps, p, legal) {
            for part in [&c.lead_in, &c.walk, &c.lead_out].into_iter().filter(|part| !part.is_empty()) {
                for line in &held {
                    // A NaN distance is not clear: it reads as a touch.
                    let g = poly_dist(part, line);
                    let at = part.iter().copied().min_by(|a, b| poly_dist(&[*a], line).total_cmp(&poly_dist(&[*b], line))).unwrap_or(part[0]);
                    seen.push((if g.is_nan() { 0.0 } else { g }, at));
                }
            }
        }
    });
}

const TOP: f64 = 25.0;
const D: f64 = 10.0;

/// The contour of the rows: tool 10 mm, stepdown 5, Bottom Z 0, 4 tabs of 5
/// mm, tab top at Z12 over the band boundaries.
fn params(lead: Lead) -> ContourParams {
    ContourParams {
        tool_diameter: D,
        stock_to_leave: 0.0,
        clearance_z: TOP + 10.0,
        retract_z: TOP + 5.0,
        top_z: TOP,
        bottom_z: 0.0,
        stepdown: 5.0,
        feed: 1000.0,
        plunge_feed: 300.0,
        climb: true,
        side: Side::Outside,
        lead,
        tolerance: 0.01,
        tab_count: 4,
        tab_width: 5.0,
        tab_height: 12.0,
        entry: Entry3D::Plunge,
        helix_radius: 1.0,
        blend_turns: false,
        blend_radius: None,
        links: Links {
            level: Link::Clearance,
            pass: Link::Retract,
            transition: None,
            approach: Approach { center_cutting: true, lead_height: 0.0, ..Approach::DEFAULT },
            ..Links::PLANAR
        },
        picks: Default::default(),
        stock_footprint: None,
        stock_solid: None,
    }
}

fn quad(f: &mut Vec<Triangle>, q: [Point3; 4]) {
    f.extend([Triangle::new(q[0], q[1], q[2]), Triangle::new(q[0], q[2], q[3])]);
}

/// The corners of the box `x0..x1` by `y0..y1` at height `z`.
fn rect([x0, x1, y0, y1]: [f64; 4], z: f64) -> [Point3; 4] {
    [Point3::new(x0, y0, z), Point3::new(x1, y0, z), Point3::new(x1, y1, z), Point3::new(x0, y1, z)]
}

/// Square steps around `(cx, 0)` from Z0 up: `(half width, top Z)`, as the
/// `stepped` of the `entry_links` rows.
fn stepped(cx: f64, steps: &[(f64, f64)]) -> Vec<Triangle> {
    let sq = |h: f64, z: f64| rect([cx - h, cx + h, -h, h], z);
    let mut f = Vec::new();
    let b = sq(steps[0].0, 0.0);
    quad(&mut f, [b[0], b[3], b[2], b[1]]);
    let mut z0 = 0.0;
    for (k, &(h, top)) in steps.iter().enumerate() {
        let (lo, hi) = (sq(h, z0), sq(h, top));
        for i in 0..4 {
            quad(&mut f, [lo[i], lo[(i + 1) % 4], hi[(i + 1) % 4], hi[i]]);
        }
        match steps.get(k + 1) {
            Some(&(inner, _)) => {
                let q = sq(inner, top);
                for i in 0..4 {
                    quad(&mut f, [hi[i], hi[(i + 1) % 4], q[(i + 1) % 4], q[i]]);
                }
            }
            None => quad(&mut f, hi),
        }
        z0 = top;
    }
    f
}

/// A box over `x0..x1` by `y0..y1` from Z0 to Top Z.
fn slab(b: [f64; 4]) -> Vec<Triangle> {
    let (lo, hi) = (rect(b, 0.0), rect(b, TOP));
    let mut f = Vec::new();
    quad(&mut f, [lo[0], lo[3], lo[2], lo[1]]);
    quad(&mut f, hi);
    for i in 0..4 {
        quad(&mut f, [lo[i], lo[(i + 1) % 4], hi[(i + 1) % 4], hi[i]]);
    }
    f
}

/// An item far from each cut: the path goes through the "Do not touch" emitter.
fn far_item() -> AvoidSpec {
    let r = D * 0.5;
    let geom = ToolGeom { radius: r, nose_radius: 0.0, flute_len: 35.0, shank_radius: r, shank_len: 20.0, holder_radius: 10.0, holder_len: 20.0 };
    AvoidSpec { items: vec![AvoidItem { label: "clamp".into(), tris: stepped(200.0, &[(5.0, TOP)]), edges: vec![] }], cutter: Cutter::flat(&geom), clearance: 1.0 }
}

/// The probe records of one run of the contour.
fn reach(run: impl FnOnce() -> Result<Toolpath, GenError>) -> (Result<Toolpath, GenError>, Vec<(f64, Point2)>) {
    SEEN.with(|s| *s.borrow_mut() = Some(Vec::new()));
    let t = run();
    (t, SEEN.with(|s| s.borrow_mut().take().unwrap_or_default()))
}

/// The bodies (each a list of meshes), plain and with the avoid emitter:
/// each kept cut stands a tool diameter less `SLACK` or more off each held
/// line. Gives the nearest approach of each run that keeps a cut beside a
/// held ring, and the count of runs that gave a path.
fn check(label: &str, bodies: &[Vec<Triangle>], lead: Lead) -> (Vec<f64>, usize) {
    let mut f = Vec::new();
    let mut b = Vec::new();
    for body in bodies {
        let n = f.len();
        f.extend_from_slice(body);
        b.push(n..f.len());
    }
    let p = params(lead);
    let top = slice::slice(&f, TOP - 1e-3).expect("the top slice");
    let runs = [
        ("plain", reach(|| contour_whole_bodies(&top, &f, &b, &p))),
        ("avoid", reach(|| contour_whole_bodies_with_avoid(&top, &f, &b, &p, &far_item(), &mut Ok).map(|(t, _)| t))),
    ];
    let (mut near, mut ok) = (Vec::new(), 0);
    for (word, (t, seen)) in runs {
        ok += usize::from(t.is_ok());
        for &(g, q) in &seen {
            assert!(g >= D - SLACK, "{word} {label} {lead:?}: a kept cut comes {g:.4} mm near a held ring's line at ({:.3}, {:.3})", q.x, q.y);
        }
        if let Some(g) = seen.iter().map(|s| s.0).reduce(f64::min) {
            near.push(g);
        }
    }
    (near, ok)
}

const LEADS: [Lead; 3] = [Lead::None, Lead::Arc { radius: 4.0 }, Lead::Linear { length: 6.0 }];

/// The rows of `contour_band_tab_depth`: the tower beside the boss at steps
/// of 0.2, 2 and 6 mm (#9944), the 100 x 30 slab with the pin at its corner,
/// the far pin, and the tower of #9257, each with no lead, an arc and a line.
#[test]
fn no_kept_cut_of_the_rows_reaches_a_held_ring() {
    let boss = stepped(0.0, &[(20.0, 10.0), (10.0, TOP)]);
    let mut rows: Vec<(String, Vec<Vec<Triangle>>)> = Vec::new();
    for s in [0.2, 2.0, 6.0] {
        rows.push((format!("step {s}"), vec![stepped(-45.0, &[(10.0 + s, 10.0), (10.0, TOP)]), boss.clone()]));
    }
    rows.push(("slab and pin".into(), vec![slab([-50.0, 50.0, -15.0, 15.0]), slab([-65.0, -59.0, -30.0, -24.0]), stepped(150.0, &[(20.0, 10.0), (10.0, TOP)])]));
    for lower in [30.0, 13.0] {
        rows.push((format!("far pin {lower}"), vec![stepped(0.0, &[(lower, 10.0), (10.0, TOP)]), stepped(100.0, &[(3.0, TOP)])]));
    }
    rows.push(("tower of #9257".into(), vec![stepped(-45.0, &[(10.0, TOP)]), boss.clone()]));
    let mut beside = Vec::new();
    for (label, bodies) in &rows {
        for lead in LEADS {
            let (near, ok) = check(label, bodies, lead);
            assert_eq!(ok, 2, "{label} {lead:?}: a run gave no path");
            if label == "step 6" {
                beside.extend(near);
            }
        }
    }
    // The 6 mm row keeps cuts beside a held ring (10.000 mm and more off its
    // line): the probe reads them, so the rows do not pass empty.
    assert!(!beside.is_empty(), "the 6 mm row: no kept cut beside a held ring");
}

/// Seeded random towers beside the boss: two or three bands under the tab
/// top, at random places, steps and leads. Deterministic and small.
#[test]
fn no_kept_cut_of_random_steps_reaches_a_held_ring() {
    let mut seed: u64 = 0x1014_0000_9944;
    let mut next = |lo: f64, hi: f64| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        lo + (hi - lo) * (seed >> 11) as f64 / (1u64 << 53) as f64
    };
    let boss = stepped(0.0, &[(20.0, 10.0), (10.0, TOP)]);
    let (mut ran, mut ok) = (0, 0);
    for k in 0..8 {
        let (x, s, s2) = (next(-75.0, -40.0), next(0.0, 8.0), next(0.0, 6.0));
        let lead = LEADS[(next(0.0, 3.0) as usize).min(2)];
        let steps: Vec<(f64, f64)> = if k % 2 == 0 { vec![(10.0 + s, 10.0), (10.0, TOP)] } else { vec![(10.0 + s + s2, 5.0), (10.0 + s, 10.0), (10.0, TOP)] };
        let label = format!("random {k}: tower X{x:.3} steps {steps:?}");
        let (_, n) = check(&label, &[stepped(x, &steps), boss.clone()], lead);
        ran += 2;
        ok += n;
    }
    assert!(ok * 2 >= ran, "{ok} of {ran} random runs gave a path");
}

//! #8925: a whole-model 2D Contour of two bodies cuts the rings of two depth
//! bands in a different order. The ridge that a vertical lead-in left in the
//! first band is stepped over in the second one, whatever ring comes first.
//!
//! Provenance: our own meshes and axial engagement check; no vendor material
//! consulted.
//!
//! Gate map: covers camcraft_motion::machining2d (contour, contour_avoid_emit, contour_ridge, contour_whole, contour_avoid_whole).

use std::ops::Range;

use camcraft_motion::approach::{Approach, Compensation};
use camcraft_motion::cl::{MoveKind, Toolpath};
use camcraft_motion::entry::Entry3D;
use camcraft_motion::geometry::{Point3, Triangle, slice};
use camcraft_motion::links::{Link, Links};
use camcraft_motion::machining2d::{ContourParams, Lead, Side, contour_whole_bodies, contour_whole_bodies_with_avoid};
use camcraft_motion::tools::ToolGeom;
use camcraft_motion::verify::{AvoidItem, AvoidSpec, Cutter};

pub(crate) const TOP: f64 = 25.0;
pub(crate) const STEP: f64 = 5.0;
pub(crate) const R: f64 = 5.0;
pub(crate) const EACH_ARM: [Option<Entry3D>; 5] = [None, Some(Entry3D::Plunge), Some(Entry3D::Arc), Some(Entry3D::Ramp), Some(Entry3D::Helix)];

fn quad(f: &mut Vec<Triangle>, p: [Point3; 4]) {
    f.push(Triangle::new(p[0], p[1], p[2]));
    f.push(Triangle::new(p[0], p[2], p[3]));
}

fn sq(cx: f64, h: f64, z: f64) -> [Point3; 4] {
    [(-h, -h), (h, -h), (h, h), (-h, h)].map(|(x, y)| Point3::new(cx + x, y, z))
}

/// Square steps around `(cx, 0)` from `z0` up: `(half width, top Z)`.
pub(crate) fn stepped(cx: f64, mut z0: f64, steps: &[(f64, f64)]) -> Vec<Triangle> {
    let mut f = Vec::new();
    let b = sq(cx, steps[0].0, z0);
    quad(&mut f, [b[0], b[3], b[2], b[1]]);
    for (k, &(h, top)) in steps.iter().enumerate() {
        let (lo, hi) = (sq(cx, h, z0), sq(cx, h, top));
        for i in 0..4 {
            let n = (i + 1) % 4;
            quad(&mut f, [lo[i], lo[n], hi[n], hi[i]]);
        }
        match steps.get(k + 1) {
            Some(&(inner, _)) => {
                let q = sq(cx, inner, top);
                for i in 0..4 {
                    let n = (i + 1) % 4;
                    quad(&mut f, [hi[i], hi[n], q[n], q[i]]);
                }
            }
            None => quad(&mut f, hi),
        }
        z0 = top;
    }
    f
}

/// The bodies of the issue: a tower, and a boss on a base that starts the
/// second band at Z 10. `tower_x` and `base_x` are their centers.
pub(crate) fn bodies(tower_x: f64, base_x: f64) -> (Vec<Triangle>, [Range<usize>; 2]) {
    let mut f = stepped(tower_x, 0.0, &[(10.0, TOP)]);
    let n = f.len();
    f.extend(stepped(base_x, 0.0, &[(20.0, 10.0), (10.0, TOP)]));
    let all = f.len();
    (f, [0..n, n..all])
}

pub(crate) fn params(height: f64, pass: Link, transition: Option<Entry3D>) -> ContourParams {
    ContourParams {
        tool_diameter: 2.0 * R,
        stock_to_leave: 0.0,
        clearance_z: TOP + 10.0,
        retract_z: TOP + 5.0,
        top_z: TOP,
        bottom_z: 0.0,
        stepdown: STEP,
        feed: 1000.0,
        plunge_feed: 300.0,
        climb: true,
        side: Side::Outside,
        lead: Lead::Linear { length: 6.0 },
        tolerance: 0.01,
        tab_count: 0,
        tab_width: 5.0,
        tab_height: 1.0,
        entry: Entry3D::Plunge,
        helix_radius: 1.0,
        blend_turns: false,
        blend_radius: None,
        links: Links {
            level: Link::Clearance,
            pass,
            transition,
            approach: Approach { center_cutting: true, lead_height: height, ..Approach::DEFAULT },
            ..Links::PLANAR
        },
        picks: Default::default(),
        stock_footprint: None,
        stock_solid: None,
    }
}

/// An item far from each cut: the path goes through the "Do not touch" emitter.
pub(crate) fn far_item() -> AvoidSpec {
    AvoidSpec {
        items: vec![AvoidItem { label: "clamp".into(), tris: stepped(200.0, 0.0, &[(5.0, TOP)]), edges: vec![] }],
        cutter: Cutter::flat(&ToolGeom {
            radius: R,
            nose_radius: 0.0,
            flute_len: 35.0,
            shank_radius: R,
            shank_len: 20.0,
            holder_radius: 10.0,
            holder_len: 20.0,
        }),
        clearance: 1.0,
    }
}

/// Both emitters over the same two bodies.
pub(crate) fn paths(tower_x: f64, base_x: f64, p: &ContourParams) -> [(&'static str, Toolpath); 2] {
    paths_of(bodies(tower_x, base_x), p)
}

pub(crate) fn paths_of((f, b): (Vec<Triangle>, [Range<usize>; 2]), p: &ContourParams) -> [(&'static str, Toolpath); 2] {
    let top = slice::slice(&f, TOP - 1e-3).unwrap();
    let plain = contour_whole_bodies(&top, &f, &b, p).unwrap();
    let (avoid, _) = contour_whole_bodies_with_avoid(&top, &f, &b, p, &far_item(), &mut Ok).unwrap();
    [("plain", plain), ("avoid", avoid)]
}

/// The deepest bite of the feeds and of the rapids, 0.05 mm inside the tool
/// radius on a 0.4 mm grid, with its place. The stock stands to `stock`. Over
/// Top Z, a feed counts when it goes under Top Z: the level at Top Z takes the
/// carried stock in one cut.
pub(crate) fn bites(t: &Toolpath, stock: f64) -> [(f64, String); 2] {
    bites_from(t, stock, 0)
}

/// As [`bites`], where the moves before the index `from` cut and do not count.
pub(crate) fn bites_from(t: &Toolpath, stock: f64, from: usize) -> [(f64, String); 2] {
    let (cell, r) = (0.4, R - 0.05);
    let (x0, y0, nx, ny) = (-100.0, -45.0, 420_usize, 225_usize);
    let mut top = vec![stock; nx * ny];
    let mut worst = [(0.0_f64, String::new()), (0.0_f64, String::new())];
    for (at, m) in t.moves.iter().enumerate() {
        let slot = usize::from(m.kind == MoveKind::Rapid);
        let counts = at >= from && (slot == 1 || stock <= TOP || m.from.z.min(m.to.z) < TOP - 1e-6);
        for (a, b) in m.segments3(0.0002) {
            let len = (b.x - a.x).hypot(b.y - a.y).hypot(b.z - a.z);
            let steps = (len / (cell * 0.5)).ceil().max(1.0) as usize;
            for s in 0..=steps {
                let u = s as f64 / steps as f64;
                let (px, py, pz) = (a.x + u * (b.x - a.x), a.y + u * (b.y - a.y), a.z + u * (b.z - a.z));
                if pz >= stock {
                    continue;
                }
                let span = |c: f64, o: f64, n: usize| (((c - r - o) / cell).floor().max(0.0) as usize)..((((c + r - o) / cell).ceil() as usize).min(n));
                for j in span(py, y0, ny) {
                    for i in span(px, x0, nx) {
                        let (cx, cy) = (x0 + (i as f64 + 0.5) * cell, y0 + (j as f64 + 0.5) * cell);
                        let h = &mut top[j * nx + i];
                        if (cx - px).powi(2) + (cy - py).powi(2) <= r * r && pz < *h {
                            if counts && *h - pz > worst[slot].0 {
                                worst[slot] = (*h - pz, format!("{:?} at ({px:.2}, {py:.2}, {pz:.2})", m.kind));
                            }
                            *h = pz;
                        }
                    }
                }
            }
        }
    }
    worst
}

pub(crate) fn assert_safe(label: &str, t: &Toolpath) {
    let [feed, rapid] = bites(t, TOP);
    assert!(feed.0 <= STEP + 1e-3, "{label}: {:.3} mm deep, {}; notes {:?}", feed.0, feed.1, t.notes);
    assert!(rapid.0 <= 1e-3, "{label}: rapid {:.3} mm into stock, {}; notes {:?}", rapid.0, rapid.1, t.notes);
}

/// The planes that the dives at the tower stop at.
fn tower_dives(t: &Toolpath, tower_x: f64) -> Vec<f64> {
    t.moves.iter().filter(|m| m.kind == MoveKind::Plunge && (m.to.x - tower_x).abs() < 25.0).map(|m| m.to.z).collect()
}

/// The rows of the issue: 6.000 and 7.054 mm deep at a stepdown of 5 mm.
#[test]
fn a_ring_that_comes_second_in_a_later_band_steps_over_its_ridge() {
    for pass in [Link::Retract, Link::Clearance, Link::KeepDown] {
        for transition in [None, Some(Entry3D::Plunge)] {
            for height in [2.0, 4.0] {
                for (word, t) in paths(-60.0, 30.0, &params(height, pass, transition)) {
                    let label = format!("{word} {pass:?} {transition:?} height {height}");
                    assert_safe(&label, &t);
                    let dives = tower_dives(&t, -60.0);
                    for z in [20.0, 15.0, 10.0, 5.0, 0.0] {
                        assert!(dives.iter().any(|d| (d - (z + height)).abs() < 1e-9), "{label}: no dive stops {height} mm over Z{z}: {dives:?}");
                    }
                }
            }
        }
    }
}

/// An arc, a ramp or a helix lands on the plane with a flat lead-in, so it
/// stands down over the ridge, by name.
#[test]
fn no_transition_lands_on_the_ridge_of_an_earlier_band() {
    for pass in [Link::Retract, Link::KeepDown] {
        for transition in [Entry3D::Arc, Entry3D::Ramp, Entry3D::Helix] {
            for height in [2.0, 4.0] {
                for (word, t) in paths(-60.0, 30.0, &params(height, pass, Some(transition))) {
                    assert_safe(&format!("{word} {pass:?} {transition:?} height {height}"), &t);
                }
            }
        }
    }
}

/// Bodies 15 mm apart, where the lead-in of the base comes over the ridge of
/// the tower. The dive that stands in for the asked entry stops at the
/// height, also where a level above an arc, a ramp or a helix gives the
/// height up (#8367).
#[test]
fn the_dive_over_a_ridge_stops_at_the_height_whatever_entry_is_asked() {
    for transition in [Entry3D::Arc, Entry3D::Ramp, Entry3D::Helix] {
        for height in [2.0, 4.0, 6.0] {
            for (word, t) in paths(-45.0, 0.0, &params(height, Link::Retract, Some(transition))) {
                assert_safe(&format!("{word} {transition:?} height {height}"), &t);
            }
        }
    }
}

/// #9037: under Keep down the levels of the first band have no lead-in, so
/// the lower band leads in over uncut stock (15.000 mm, 19.063 mm with the
/// arc). Its leads go down one stepdown at a time, whatever entry is asked.
#[test]
fn a_later_band_leads_in_one_stepdown_at_a_time_under_keep_down() {
    for transition in EACH_ARM {
        for height in [0.0, 4.0] {
            let mut p = params(height, Link::Retract, transition);
            p.links.level = Link::KeepDown;
            for (word, t) in paths(-60.0, 30.0, &p) {
                assert_safe(&format!("{word} {transition:?} height {height}"), &t);
                assert!(t.notes.iter().any(|n| n.contains("the depth bands above left stock")), "{word} {transition:?}: {:?}", t.notes);
            }
        }
    }
}

/// #9037, the entry Ramp: the "Do not touch" emitter took the transition's
/// dive there and cut 20.000 mm.
#[test]
fn the_entry_ramp_into_a_later_band_is_safe_in_both_emitters() {
    let mut f = stepped(-50.0, 0.0, &[(10.0, TOP)]);
    let n = f.len();
    f.extend(stepped(45.0, 0.0, &[(10.0, 5.0), (7.0, TOP)]));
    let all = f.len();
    let mut p = params(0.0, Link::Retract, Some(Entry3D::Plunge));
    p.links.level = Link::KeepDown;
    p.entry = Entry3D::Ramp;
    for (word, t) in paths_of((f, [0..n, n..all]), &p) {
        assert_safe(word, &t);
    }
}

/// The job of the review of #8961: the dive over a ridge took the place of a
/// Ramp or a Helix that cuts its own way down, over stock of three stepdowns
/// (14.688 mm). The Arc is the same place with an entry that stands down.
#[test]
fn a_ridge_dive_never_meets_more_than_one_stepdown() {
    let mut f = stepped(0.0, 0.0, &[(20.0, 10.0), (10.0, TOP)]);
    let n = f.len();
    f.extend(stepped(45.0, 0.0, &[(10.0, 5.0), (7.0, TOP)]));
    let all = f.len();
    for entry in [Entry3D::Ramp, Entry3D::Helix, Entry3D::Arc] {
        for transition in [Entry3D::Plunge, Entry3D::Arc] {
            for height in [0.0, 2.0, 4.0] {
                let mut p = params(height, Link::Retract, Some(transition));
                p.links.level = Link::KeepDown;
                p.entry = entry;
                for (word, t) in paths_of((f.clone(), [0..n, n..all]), &p) {
                    assert_safe(&format!("{word} {entry:?} {transition:?} height {height}"), &t);
                }
            }
        }
    }
}

/// The lane of a wall arc is read as the leads are: with a step at Z 18 the
/// arc into the lower band came down over stock of more than one stepdown
/// (9.848 mm, the bodies of #9038; 8.567 mm with an Arc lead).
#[test]
fn the_lane_of_a_wall_arc_is_cut_before_the_arc() {
    for (tower_x, base_x) in [(-60.0, 30.0), (-45.0, 0.0)] {
        let mut f = stepped(tower_x, 0.0, &[(10.0, TOP)]);
        let n = f.len();
        f.extend(stepped(base_x, 0.0, &[(20.0, 18.0), (10.0, TOP)]));
        let all = f.len();
        for lead in [Lead::Linear { length: 6.0 }, Lead::Arc { radius: 4.0 }] {
            let mut p = params(0.0, Link::Retract, Some(Entry3D::Arc));
            p.links.level = Link::Retract;
            p.lead = lead;
            for (word, t) in paths_of((f.clone(), [0..n, n..all]), &p) {
                assert_safe(&format!("{word} tower at {tower_x} {lead:?}"), &t);
            }
        }
    }
}

/// An arc starts nearer than its nominal radius. A ring that comes down over
/// its own cuts has an open lane there: nothing is stepped, and a job with
/// compensation in the control is cut, not refused.
#[test]
fn an_arc_over_its_own_cuts_is_not_stepped_and_not_refused() {
    let each = [Compensation::Computer, Compensation::Control, Compensation::Wear];
    for (compensation, transition) in each.into_iter().flat_map(|c| [(c, None), (c, Some(Entry3D::Plunge)), (c, Some(Entry3D::Arc))]) {
        let mut p = params(0.0, Link::Retract, transition);
        p.links.level = Link::Retract;
        p.entry = Entry3D::Arc;
        p.lead = Lead::Perpendicular { length: 8.0 };
        p.links.approach.compensation = compensation;
        for (word, t) in paths(-60.0, 30.0, &p) {
            let label = format!("{word} {compensation:?} {transition:?}");
            assert_safe(&label, &t);
            assert!(!t.notes.iter().any(|n| n.contains("the depth bands above left stock")), "{label}: {:?}", t.notes);
        }
    }
}

/// Under Keep down the lower levels of the first band post no wall arc, so
/// the lane of the arc stands several stepdowns high at the later band and is
/// stepped. Compensation in the control never gets there: it is refused with
/// a keep-down link.
#[test]
fn a_lane_that_keep_down_left_uncut_is_stepped() {
    let mut p = params(0.0, Link::Retract, Some(Entry3D::Arc));
    p.links.level = Link::KeepDown;
    p.entry = Entry3D::Arc;
    p.lead = Lead::Perpendicular { length: 8.0 };
    for (word, t) in paths(-60.0, 30.0, &p) {
        assert_safe(word, &t);
        assert!(t.notes.iter().any(|n| n.contains("the depth bands above left stock")), "{word}: {:?}", t.notes);
    }
    p.links.approach.compensation = Compensation::Control;
    let (f, b) = bodies(-60.0, 30.0);
    let top = slice::slice(&f, TOP - 1e-3).unwrap();
    let why = format!("{:?}", contour_whole_bodies(&top, &f, &b, &p).err());
    assert!(why.contains("control compensation needs Clearance or Retract links"), "{why}");
}

/// The second ring of a later band is entered by the asked Arc. Here the cuts
/// of the other body opened its leads and not the longer lane of the arc: the
/// arc cuts its own way down (9.871 mm at once when it does not).
#[test]
fn the_asked_arc_onto_a_second_ring_opens_its_own_lane() {
    for x in [41.0, 43.0, -65.0] {
        let mut f = stepped(x, 0.0, &[(10.0, TOP)]);
        let n = f.len();
        f.extend(stepped(0.0, 0.0, &[(20.0, 5.0), (10.0, TOP)]));
        let all = f.len();
        for length in [0.5, 2.0] {
            let mut p = params(0.0, Link::Retract, Some(Entry3D::Plunge));
            p.links.level = Link::KeepDown;
            p.entry = Entry3D::Arc;
            p.lead = Lead::Linear { length };
            for (word, t) in paths_of((f.clone(), [0..n, n..all]), &p) {
                assert_safe(&format!("{word} tower at {x} lead {length}"), &t);
            }
        }
    }
}

/// The controls: the bodies in exchanged places, and no lead-in height. The
/// second ring keeps its flat link where no ridge stands under its lead-in.
#[test]
fn the_exchanged_bodies_and_no_height_keep_one_stepdown() {
    for transition in EACH_ARM {
        for (word, t) in paths(30.0, -60.0, &params(4.0, Link::Clearance, transition)) {
            assert_safe(&format!("{word} exchanged {transition:?}"), &t);
        }
        for (word, t) in paths(-60.0, 30.0, &params(0.0, Link::Clearance, transition)) {
            assert_safe(&format!("{word} height 0 {transition:?}"), &t);
            assert!(!t.notes.iter().any(|n| n.contains("left a ridge there")), "{word}: {:?}", t.notes);
        }
    }
}

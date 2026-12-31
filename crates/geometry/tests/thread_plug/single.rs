//! One through thread: watertight, exact bore radius, exact volume,
//! locality, restore and an oblique axis.

use camcraft_geometry::geometry::{Point3, Triangle};
use camcraft_geometry::thread_plug::{expected_volume_change, plug, volume_window, PlugOptions, PlugThread, Plugged};

use crate::fixture::{assert_watertight, facets, finds, plug_thread, polygon_area, same_bits, tube, volume};

const LEN: f64 = 12.0;

/// Plug the one thread of an M`major` tube with bore radius `rb`.
fn plug_one(major: f64, pitch: f64, rb: f64) -> (Vec<Triangle>, PlugThread, Plugged) {
    let m = tube(major, pitch, LEN, major);
    let f = finds(&m);
    assert_eq!(f.len(), 1, "one find");
    let t = plug_thread(&m, &f[0], 1, rb);
    let orig = facets(&m);
    let out = plug(&orig, std::slice::from_ref(&t), PlugOptions::default()).expect("plugged");
    (orig, t, out)
}

/// The facets of `out` that are new (after the kept ones).
fn new_facets(out: &Plugged) -> &[Triangle] {
    let kept = out.map.iter().filter(|m| m.is_some()).count();
    &out.facets[kept..]
}

fn radial(p: Point3) -> f64 {
    (p.x * p.x + p.y * p.y).sqrt()
}

fn check_plug(major: f64, pitch: f64, rb: f64) {
    let (orig, t, out) = plug_one(major, pitch, rb);
    assert_watertight(&out.facets);
    // The bore wall: every facet square to z has its vertices on rb.
    let n = out.bores[0].1;
    let wall: Vec<&Triangle> = new_facets(&out).iter().filter(|f| f.normal().z.abs() < 1e-9).collect();
    assert_eq!(wall.len(), 2 * n, "two facets per bore side");
    for f in &wall {
        for p in [f.a, f.b, f.c] {
            assert!((radial(p) - rb).abs() < 1e-9, "wall vertex at r {} not {rb}", radial(p));
        }
    }
    // The exact volume of the result: the outer prism minus the bore prism.
    let expected = (polygon_area(96, major) - polygon_area(n, rb)) * LEN;
    let got = volume(&out.facets);
    assert!((got - expected).abs() < 1e-6 * expected, "volume {got}, expected {expected}");
    // The change agrees with the analytic net amount of the post-condition.
    let delta = got - volume(&orig);
    let analytic = expected_volume_change(&t);
    let window = volume_window(analytic, &[&t], PlugOptions::default().chord_mm);
    assert!((delta - analytic).abs() <= window, "change {delta}, analytic {analytic} +/- {window}");
    // Every facet away from the thread is kept, bit for bit.
    for (i, f) in orig.iter().enumerate() {
        let touched = t.thread_facets.contains(&i) || t.end_facets.contains(&i);
        match out.map[i] {
            Some(j) => assert!(!touched && same_bits(&[out.facets[j]], &[*f]), "facet {i}"),
            None => assert!(touched, "facet {i} removed but not of the thread"),
        }
    }
}

#[test]
fn m6_plugs_watertight_at_the_tap_drill() {
    check_plug(6.0, 1.0, 2.5);
}

#[test]
fn m8_plugs_watertight_at_the_tap_drill() {
    check_plug(8.0, 1.25, 3.4);
}

#[test]
fn m10_plugs_watertight_at_the_tap_drill() {
    check_plug(10.0, 1.5, 4.25);
}

#[test]
fn bore_equal_to_the_crest_plugs_and_the_volume_grows() {
    let minor = 8.0 - 1.0825 * 1.25;
    check_plug(8.0, 1.25, minor / 2.0);
    let (orig, _, out) = plug_one(8.0, 1.25, minor / 2.0);
    assert!(volume(&out.facets) > volume(&orig), "the groove is filled");
}

#[test]
fn trimmed_crest_still_grows_by_the_net_amount() {
    // The tap drill is over the crest: the crest ring is cut, the groove
    // outside the bore is filled; the net change is positive here.
    let (orig, t, out) = plug_one(8.0, 1.25, 3.4);
    let delta = volume(&out.facets) - volume(&orig);
    assert!(delta > 0.0 && expected_volume_change(&t) > 0.0);
}

#[test]
fn empty_set_restores_the_original_bit_for_bit() {
    let m = tube(8.0, 1.25, LEN, 8.0);
    let orig = facets(&m);
    let out = plug(&orig, &[], PlugOptions::default()).expect("restore");
    assert!(same_bits(&out.facets, &orig));
    assert_eq!(out.map, (0..orig.len()).map(Some).collect::<Vec<_>>());
    assert!(out.bores.is_empty());
}

#[test]
fn left_hand_thread_plugs_the_same_way() {
    let m = tube(8.0, 1.25, LEN, 8.0).mirrored();
    let f = finds(&m);
    let t = plug_thread(&m, &f[0], 1, 3.4);
    let out = plug(&facets(&m), &[t], PlugOptions::default()).expect("plugged");
    assert_watertight(&out.facets);
}

#[test]
fn oblique_axis_plugs_watertight() {
    let m = tube(8.0, 1.25, LEN, 8.0);
    let f = finds(&m);
    let mut t = plug_thread(&m, &f[0], 1, 3.4);
    let (s, c) = (0.5f64, 0.75f64.sqrt());
    let rot = |p: Point3| Point3::new(p.x, c * p.y - s * p.z, s * p.y + c * p.z);
    let orig: Vec<Triangle> = facets(&m).iter().map(|f| Triangle::new(rot(f.a), rot(f.b), rot(f.c))).collect();
    t.axis_origin = rot(t.axis_origin);
    t.axis_dir = rot(t.axis_dir);
    let out = plug(&orig, &[t], PlugOptions::default()).expect("plugged");
    assert_watertight(&out.facets);
}

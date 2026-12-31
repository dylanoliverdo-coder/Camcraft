//! Two threads that share both end faces (plan review blocker 1): any
//! order and any subset plugs watertight from the one snapshot.

use camcraft_geometry::geometry::Triangle;
use camcraft_geometry::thread_plug::{plug, PlugOptions, PlugThread};

use crate::fixture::{assert_watertight, facets, finds, plug_thread, polygon_area, same_bits, volume, CELL};
use crate::thread_util::{Model, Spec};

const LEN: f64 = 12.0;

fn spec(major: f64, pitch: f64) -> Spec {
    let mut s = Spec::iso(major, pitch, LEN);
    s.outer = 6.0;
    s
}

/// The plate, its facets, and thread A (M8, id 1) and B (M6, id 2).
fn setup() -> (Model, Vec<Triangle>, PlugThread, PlugThread) {
    let m = crate::fixture::plate([spec(8.0, 1.25), spec(6.0, 1.0)]);
    let f = finds(&m);
    assert_eq!(f.len(), 2, "two finds: {f:#?}");
    let a = plug_thread(&m, &f[0], 1, 3.4);
    let b = plug_thread(&m, &f[1], 2, 2.5);
    assert_eq!(a.end_facets, b.end_facets, "the two threads share their end faces");
    let orig = facets(&m);
    (m, orig, a, b)
}

#[test]
fn plate_fixture_is_watertight() {
    let (_, orig, _, _) = setup();
    assert_watertight(&orig);
}

#[test]
fn both_threads_plug_watertight_in_either_order() {
    let (_, orig, a, b) = setup();
    let ab = plug(&orig, &[a.clone(), b.clone()], PlugOptions::default()).expect("A and B");
    let ba = plug(&orig, &[b, a], PlugOptions::default()).expect("B and A");
    assert_watertight(&ab.facets);
    assert!(same_bits(&ab.facets, &ba.facets), "the order of the set does not matter");
    assert_eq!(ab.map, ba.map);
    // The exact volume: the plate prism minus the two bore prisms.
    let (na, nb) = (ab.bores[0].1, ab.bores[1].1);
    let expected = (8.0 * CELL * CELL - polygon_area(na, 3.4) - polygon_area(nb, 2.5)) * LEN;
    let got = volume(&ab.facets);
    assert!((got - expected).abs() < 1e-6 * expected, "volume {got}, expected {expected}");
}

#[test]
fn one_thread_of_two_keeps_the_other_bit_identical() {
    let (_, orig, a, b) = setup();
    for (on, off) in [(&a, &b), (&b, &a)] {
        let out = plug(&orig, std::slice::from_ref(on), PlugOptions::default()).expect("one thread");
        assert_watertight(&out.facets);
        for &i in &off.thread_facets {
            let j = out.map[i].expect("the other thread is kept");
            assert!(same_bits(&[out.facets[j]], &[orig[i]]), "facet {i} of the other thread");
        }
    }
}

#[test]
fn a_then_b_from_the_snapshot_equals_b_alone() {
    // Replace A and B, then restore A: the facets are plug(original, {B}).
    let (_, orig, a, b) = setup();
    let both = plug(&orig, &[a.clone(), b.clone()], PlugOptions::default()).expect("A and B");
    assert_watertight(&both.facets);
    let only_b = plug(&orig, std::slice::from_ref(&b), PlugOptions::default()).expect("B");
    let again = plug(&orig, std::slice::from_ref(&b), PlugOptions::default()).expect("B again");
    assert!(same_bits(&only_b.facets, &again.facets), "plug is deterministic");
    for &i in &a.thread_facets {
        assert!(only_b.map[i].is_some_and(|j| same_bits(&[only_b.facets[j]], &[orig[i]])));
    }
    let none = plug(&orig, &[], PlugOptions::default()).expect("restore all");
    assert!(same_bits(&none.facets, &orig));
}

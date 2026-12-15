//! Each post-condition refuses a result that breaks it: a flipped facet,
//! a moved kept facet, a bore vertex inside the radius, a moved bounding
//! box, and a volume change that disagrees with the measured profile.

use camcraft_geometry::geometry::{Point3, Triangle};
use camcraft_geometry::thread_plug::{plug, verify, PlugCause, PlugOptions, PlugThread, Plugged};

use crate::fixture::{facets, finds, plug_thread, tube};

fn setup() -> (Vec<Triangle>, PlugThread, Plugged) {
    let m = tube(8.0, 1.25, 12.0, 8.0);
    let t = plug_thread(&m, &finds(&m)[0], 1, 3.4);
    let orig = facets(&m);
    let out = plug(&orig, std::slice::from_ref(&t), PlugOptions::default()).expect("plugged");
    (orig, t, out)
}

fn cause(orig: &[Triangle], t: &PlugThread, out: &Plugged) -> PlugCause {
    verify(orig, std::slice::from_ref(t), out, PlugOptions::default()).expect_err("refused").cause
}

fn kept(out: &Plugged) -> usize {
    out.map.iter().filter(|m| m.is_some()).count()
}

#[test]
fn the_real_result_passes_verify() {
    let (orig, t, out) = setup();
    verify(&orig, &[t], &out, PlugOptions::default()).expect("passes");
}

#[test]
fn a_flipped_facet_is_not_closed() {
    let (orig, t, mut out) = setup();
    let k = kept(&out);
    let f = &mut out.facets[k];
    std::mem::swap(&mut f.b, &mut f.c);
    assert_eq!(cause(&orig, &t, &out), PlugCause::PostNotClosed);
}

#[test]
fn a_moved_kept_facet_breaks_locality() {
    let (orig, t, mut out) = setup();
    let kept_ids: Vec<usize> = (0..out.map.len()).filter(|&i| out.map[i].is_some()).take(2).collect();
    out.map.swap(kept_ids[0], kept_ids[1]);
    assert_eq!(cause(&orig, &t, &out), PlugCause::PostLocality);
}

#[test]
fn a_bore_vertex_inside_the_radius_refuses() {
    let (orig, t, mut out) = setup();
    let k = kept(&out);
    let shrink = |p: Point3| {
        let r = (p.x * p.x + p.y * p.y).sqrt();
        if (r - 3.4).abs() < 1e-9 { Point3::new(p.x * 0.9, p.y * 0.9, p.z) } else { p }
    };
    for f in &mut out.facets[k..] {
        *f = Triangle::new(shrink(f.a), shrink(f.b), shrink(f.c));
    }
    assert_eq!(cause(&orig, &t, &out), PlugCause::PostRadius);
}

#[test]
fn a_moved_bounding_box_refuses() {
    let (orig, t, mut out) = setup();
    let p = |x: f64, y: f64, z: f64| Point3::new(x, y, z + 100.0);
    let (a, b, c, d) = (p(0.0, 0.0, 0.0), p(1.0, 0.0, 0.0), p(0.0, 1.0, 0.0), p(0.0, 0.0, 1.0));
    out.facets.extend([Triangle::new(a, c, b), Triangle::new(a, b, d), Triangle::new(b, c, d), Triangle::new(c, a, d)]);
    assert_eq!(cause(&orig, &t, &out), PlugCause::PostBounds);
}

#[test]
fn a_volume_change_off_the_profile_refuses() {
    let (orig, mut t, _) = setup();
    t.root_width = 0.0;
    t.crest_width = 0.9 * t.pitch;
    let err = plug(&orig, &[t], PlugOptions::default()).expect_err("refused");
    assert!(matches!(err.cause, PlugCause::PostVolume { .. }), "{err}");
    assert_eq!(err.thread, Some(1));
}

#[test]
fn a_sliver_facet_refuses() {
    // A closed pillow of two facets with almost no area.
    let (orig, t, mut out) = setup();
    let (p, q, r) = (Point3::new(5.0, 0.0, 6.0), Point3::new(6.0, 0.0, 6.0), Point3::new(5.5, 1e-12, 6.0));
    out.facets.extend([Triangle::new(p, q, r), Triangle::new(p, r, q)]);
    assert_eq!(cause(&orig, &t, &out), PlugCause::PostDegenerate);
}

#[test]
fn a_kept_facet_with_other_bits_breaks_locality() {
    // The same triangle with its corners turned: still closed, but no
    // longer bit-identical to the original.
    let (orig, t, mut out) = setup();
    let j = out.map.iter().flatten().copied().next().expect("a kept facet");
    let f = out.facets[j];
    out.facets[j] = Triangle::new(f.b, f.c, f.a);
    assert_eq!(cause(&orig, &t, &out), PlugCause::PostLocality);
}

#[test]
fn a_map_that_is_not_one_to_one_breaks_locality() {
    // One kept facet is left out of the map: the map no longer covers the
    // kept facets one to one.
    let (orig, t, mut out) = setup();
    let i = out.map.iter().position(|m| m.is_some()).expect("a kept facet");
    out.map[i] = None;
    assert_eq!(cause(&orig, &t, &out), PlugCause::PostLocality);
}

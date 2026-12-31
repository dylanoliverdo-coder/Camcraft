//! Pins of the modeled-thread detector (#6374 slice S2): synthetic M6, M8
//! and M10 internal threads read exactly; each class B cause that the
//! detector can see is named; non-threads give no find; degenerate input
//! refuses cleanly. Gate map: covers camcraft_kernel::thread_detect,
//! camcraft_kernel::brep_view.
//! Provenance: ISO 68-1 profiles swept on a circular helix (thread_util).

mod thread_util;
#[path = "thread_detect/brep_view.rs"]
mod brep_view;
#[path = "thread_detect/ends.rs"]
mod ends;
#[path = "thread_detect/fuzz.rs"]
mod fuzz;
#[path = "thread_detect/refusals.rs"]
mod refusals;

use camcraft_kernel::CancelToken;
use camcraft_kernel::thread_detect::{
    DetectLimits, Detection, EndKind, FaceKind, Hand, ThreadCause, ThreadFind, detect,
};
use thread_util::{Model, Spec, thread};

/// The finds of a model that must detect completely.
pub fn finds(m: &Model) -> Vec<ThreadFind> {
    match detect(&m.input(), DetectLimits::default(), &CancelToken::new()) {
        Ok(Detection::Complete(f)) => f,
        other => panic!("expected a complete detection, got {other:?}"),
    }
}

/// The one find of a model.
pub fn one(m: &Model) -> ThreadFind {
    let f = finds(m);
    assert_eq!(f.len(), 1, "expected one find, got {f:#?}");
    f.into_iter().next().unwrap()
}

fn close(a: f64, b: f64, tol: f64, what: &str) {
    assert!((a - b).abs() <= tol, "{what}: {a} is not {b} within {tol}");
}

#[test]
fn generator_makes_closed_outward_meshes() {
    let m = thread(&Spec::iso(8.0, 1.25, 16.0));
    assert!(thread_util::clip::volume(&m) > 0.0, "wound outward");
    let mut uses = std::collections::HashMap::new();
    for t in &m.triangles {
        for k in 0..3 {
            let (a, b) = (t[k], t[(k + 1) % 3]);
            *uses.entry((a.min(b), a.max(b))).or_insert(0) += 1;
        }
    }
    assert!(uses.values().all(|&n| n == 2), "every side used twice");
}

#[test]
fn m6_m8_m10_read_exactly() {
    for (d, p, len) in [(6.0, 1.0, 12.0), (8.0, 1.25, 16.0), (10.0, 1.5, 15.0)] {
        let f = one(&thread(&Spec::iso(d, p, len)));
        let what = format!("M{d}x{p}");
        assert!(f.causes.is_empty(), "{what}: {:?}", f.causes);
        close(f.major_mm, d, 1e-9, &what);
        close(f.minor_mm, d - 1.0825 * p, 1e-9, &what);
        close(f.bottom, 0.0, 1e-9, &what);
        close(f.top, len, 1e-9, &what);
        assert_eq!(f.axis_dir, [0.0, 0.0, 1.0]);
        assert!(f.axis_origin.iter().all(|c| c.abs() < 1e-9));
        assert!(f.through && f.ends == [EndKind::Open, EndKind::Open], "{what}: {:?}", f.ends);
        let h = f.helix.expect("a fitted helix");
        close(h.pitch_mm, p, 1e-4, &what);
        close(h.lead_mm, p, 1e-4, &what);
        assert_eq!((h.starts, h.hand, h.chains), (1, Hand::Right, 4), "{what}");
        close(h.flank_deg, 60.0, 0.05, &what);
        close(h.root_width_mm, p / 8.0, 2e-3, &what);
        close(h.crest_width_mm, p / 4.0, 2e-3, &what);
        assert!(h.turns > len / p - 1.5 && h.turns <= len / p + 1e-3, "{what}: {} turns", h.turns);
        assert!(h.max_residual_mm < 1e-3, "{what}: residual {}", h.max_residual_mm);
        assert_eq!(f.thread_faces, vec![3, 4, 5, 6]);
    }
}

#[test]
fn a_left_hand_view_reads_left() {
    let f = one(&thread(&Spec::iso(8.0, 1.25, 16.0)).mirrored());
    let h = f.helix.expect("a fitted helix");
    assert_eq!(h.hand, Hand::Left);
    close(h.pitch_mm, 1.25, 1e-4, "left-hand pitch");
    assert!(f.causes.is_empty(), "{:?}", f.causes);
}

#[test]
fn a_two_start_view_reads_two_starts() {
    let mut s = Spec::iso(10.0, 1.5, 15.0);
    s.starts = 2;
    let f = one(&thread(&s));
    let h = f.helix.expect("a fitted helix");
    assert_eq!((h.starts, h.chains), (2, 8));
    close(h.lead_mm, 3.0, 1e-4, "lead");
    close(h.pitch_mm, 1.5, 1e-4, "pitch");
    assert_eq!(f.causes, vec![ThreadCause::MultiStart]);
}

#[test]
fn a_tapered_view_is_named() {
    let mut s = Spec::iso(10.0, 1.5, 12.0);
    s.taper = 1.0 / 32.0;
    let f = one(&thread(&s));
    assert!(f.causes.contains(&ThreadCause::Tapered), "{:?}", f.causes);
    close(f.helix.expect("a fitted helix").pitch_mm, 1.5, 1e-3, "taper pitch");
    // The larger root at the top, the smaller crest at the bottom.
    close(f.major_mm, 2.0 * (5.0 + 12.0 / 32.0), 1e-9, "taper major");
    close(f.minor_mm, 10.0 - 1.0825 * 1.5, 1e-9, "taper minor");
}

#[test]
fn a_crest_off_its_surface_is_named() {
    let mut m = thread(&Spec::iso(8.0, 1.25, 16.0));
    // The crest vertices lie 0.03 mm off the declared crest radius.
    let r = (8.0 - 1.0825 * 1.25) / 2.0 - 0.03;
    m.faces[thread_util::CREST as usize] = FaceKind::Cylinder { origin: [0.0; 3], axis: [0.0, 0.0, 1.0], radius: r };
    assert!(one(&m).causes.contains(&ThreadCause::Tapered));
}

#[test]
fn crest_faces_that_disagree_are_named() {
    let mut s = Spec::iso(8.0, 1.25, 16.0);
    s.crest_split = true;
    let mut m = thread(&s);
    let r = (8.0 - 1.0825 * 1.25) / 2.0 + 0.015;
    let last = m.faces.len() - 1;
    m.faces[last] = FaceKind::Cylinder { origin: [0.0; 3], axis: [0.0, 0.0, 1.0], radius: r };
    assert!(one(&m).causes.contains(&ThreadCause::Tapered));
}

#[test]
fn a_reversed_axis_reads_the_same() {
    let base = thread(&Spec::iso(8.0, 1.25, 16.0));
    let mut m = base.clone();
    for f in &mut m.faces {
        if let FaceKind::Cylinder { axis, .. } = f {
            *axis = [0.0, 0.0, -1.0];
        }
    }
    assert_eq!(one(&m), one(&base));
}

#[test]
fn a_55_degree_view_is_named() {
    let f = one(&thread(&Spec::iso(8.0, 1.25, 16.0).with_flank_deg(55.0)));
    assert_eq!(f.causes, vec![ThreadCause::FlankAngle]);
    close(f.helix.expect("a fitted helix").flank_deg, 55.0, 0.1, "flank angle");
}

#[test]
fn a_one_turn_view_is_partial() {
    let f = one(&thread(&Spec::iso(8.0, 1.25, 1.9)));
    assert!(f.causes.contains(&ThreadCause::Partial), "{:?}", f.causes);
    assert!(f.helix.expect("a fitted helix").turns < 2.0);
}

#[test]
fn one_crest_face_and_one_per_turn_read_the_same() {
    let base = Spec::iso(8.0, 1.25, 16.0);
    let mut split = base.clone();
    split.crest_split = true;
    let (a, b) = (one(&thread(&base)), one(&thread(&split)));
    assert!(b.thread_faces.len() > a.thread_faces.len() + 10, "{:?}", b.thread_faces);
    for (x, y) in [(a.major_mm, b.major_mm), (a.minor_mm, b.minor_mm), (a.bottom, b.bottom), (a.top, b.top)] {
        close(x, y, 1e-12, "split crest");
    }
    assert_eq!((a.causes.clone(), a.ends, a.through), (b.causes.clone(), b.ends, b.through));
    let (ha, hb) = (a.helix.expect("helix a"), b.helix.expect("helix b"));
    assert_eq!((ha.starts, ha.hand, ha.chains), (hb.starts, hb.hand, hb.chains));
    close(ha.pitch_mm, hb.pitch_mm, 1e-12, "pitch");
}

#[test]
fn a_varying_pitch_is_named() {
    let mut m = thread(&Spec::iso(8.0, 1.25, 16.0));
    for p in &mut m.positions {
        p[2] += 0.002 * p[2] * p[2];
    }
    let f = one(&m);
    assert!(f.causes.contains(&ThreadCause::PitchNotConstant), "{:?}", f.causes);
}

#[test]
fn vertex_noise_keeps_the_reading() {
    let mut m = thread(&Spec::iso(8.0, 1.25, 16.0));
    let mut seed = 7u64;
    for p in &mut m.positions {
        for c in p.iter_mut() {
            *c += fuzz::noise(&mut seed) * 0.004;
        }
    }
    let f = one(&m);
    assert!(f.causes.is_empty(), "{:?}", f.causes);
    close(f.helix.expect("a fitted helix").pitch_mm, 1.25, 2e-3, "noisy pitch");
}

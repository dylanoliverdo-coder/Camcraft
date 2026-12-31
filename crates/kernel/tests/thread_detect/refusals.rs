//! Refusals and non-finds of the thread detector (#6374 S2): non-threads
//! give no find, the known sharp-V miss gives no find, the budget, the
//! cancel token and an open mesh give `NotChecked`, malformed input is an
//! error, and a cut or unreadable thread is named.

use camcraft_kernel::CancelToken;
use camcraft_kernel::thread_detect::{
    DetectLimits, Detection, FaceKind, NotChecked, ThreadCause, detect, face_kind,
};
use solidcore_record::brep::{Frame, Surface};

use crate::thread_util::{CREST, FLANK_B, ROOT, Spec, stepped_bore, thread};
use crate::{finds, one};

fn m8() -> crate::thread_util::Model {
    thread(&Spec::iso(8.0, 1.25, 16.0))
}

#[test]
fn a_helical_groove_on_a_shaft_gives_no_find() {
    let mut s = Spec::iso(12.0, 3.0, 15.0);
    // A narrow groove 0.5 deep in a wide land: the material is inside.
    (s.minor, s.root_w, s.flank_a, s.crest_w, s.flank_b) = (11.0, 2.0, 0.2, 0.6, 0.2);
    s.external = true;
    assert!(finds(&thread(&s)).is_empty());
}

#[test]
fn a_stepped_bore_gives_no_find() {
    assert!(finds(&stepped_bore(3.0, 5.0, 9.0, 64)).is_empty());
}

#[test]
fn a_sharp_v_view_gives_no_find_the_known_miss() {
    let mut s = Spec::iso(8.0, 1.25, 16.0);
    // No crest and no root flat: no cylinder face at all.
    (s.root_w, s.crest_w, s.flank_a, s.flank_b) = (0.0, 0.0, 0.625, 0.625);
    s.minor = 8.0 - 2.0 * 0.625 / 30f64.to_radians().tan();
    let m = thread(&s);
    assert!(!m.tri_face.iter().any(|&f| f == ROOT || f == CREST), "no flats were made");
    assert!(finds(&m).is_empty());
}

#[test]
fn plane_through_reads_as_plane() {
    let p = Surface::PlaneThrough { origin: [1.0, 2.0, 3.0], u_point: [2.0, 2.0, 3.0], v_point: [1.0, 3.0, 3.0] };
    assert_eq!(face_kind(&p), FaceKind::Plane { origin: [1.0, 2.0, 3.0], normal: [0.0, 0.0, 1.0] });
    let q = Surface::Plane { origin: [0.0; 3], u_axis: [1.0, 0.0, 0.0], v_axis: [0.0, 1.0, 0.0] };
    assert_eq!(face_kind(&q), FaceKind::Plane { origin: [0.0; 3], normal: [0.0, 0.0, 1.0] });
    let frame = Frame { origin: [0.0, 0.0, 5.0], x_axis: [0.0, 1.0, 0.0], y_axis: [0.0, 0.0, 1.0] };
    let c = Surface::Cylinder { frame: frame.clone(), radius: 4.0 };
    assert_eq!(face_kind(&c), FaceKind::Cylinder { origin: [0.0, 0.0, 5.0], axis: [1.0, 0.0, 0.0], radius: 4.0 });
    let k = Surface::Cone { frame, radius_at_origin: 2.0, half_angle: 0.1 };
    assert!(matches!(face_kind(&k), FaceKind::Cone { axis: [1.0, 0.0, 0.0], .. }));
    let s = Surface::Spline { u_knots: vec![], v_knots: vec![], points: vec![] };
    assert_eq!(face_kind(&s), FaceKind::Spline);
    let bad = Frame { origin: [0.0; 3], x_axis: [1.0, 0.0, 0.0], y_axis: [1.0, 0.0, 0.0] };
    assert_eq!(face_kind(&Surface::Cylinder { frame: bad, radius: 1.0 }), FaceKind::Other);
    let flat = Surface::PlaneThrough { origin: [0.0; 3], u_point: [1.0, 0.0, 0.0], v_point: [2.0, 0.0, 0.0] };
    assert_eq!(face_kind(&flat), FaceKind::Other, "collinear points give no plane");
}

#[test]
fn the_face_budget_gives_not_checked() {
    let m = m8();
    let tight = DetectLimits { max_fit_faces: 3 };
    let got = detect(&m.input(), tight, &CancelToken::new());
    assert_eq!(got, Ok(Detection::NotChecked(NotChecked::OverBudget { faces: 4, budget: 3 })));
    let exact = DetectLimits { max_fit_faces: 4 };
    assert!(matches!(detect(&m.input(), exact, &CancelToken::new()), Ok(Detection::Complete(f)) if f.len() == 1));
}

#[test]
fn the_cancel_token_gives_not_checked() {
    let stop = CancelToken::new();
    stop.cancel();
    let got = detect(&m8().input(), DetectLimits::default(), &stop);
    assert_eq!(got, Ok(Detection::NotChecked(NotChecked::Cancelled)));
    let empty = crate::thread_util::Model::default();
    let got = detect(&empty.input(), DetectLimits::default(), &stop);
    assert_eq!(got, Ok(Detection::NotChecked(NotChecked::Cancelled)), "checked before any work");
    // The second poll is the one inside the candidate loop.
    let late = CancelToken::after_polls(2);
    let got = detect(&m8().input(), DetectLimits::default(), &late);
    assert_eq!(got, Ok(Detection::NotChecked(NotChecked::Cancelled)), "checked per candidate");
}

#[test]
fn an_open_shell_gives_not_checked() {
    let mut m = m8();
    m.triangles.truncate(m.triangles.len() - 5);
    m.tri_face.truncate(m.triangles.len());
    let got = detect(&m.input(), DetectLimits::default(), &CancelToken::new());
    assert!(matches!(got, Ok(Detection::NotChecked(NotChecked::OpenMesh { open_sides })) if open_sides > 0), "{got:?}");
}

#[test]
fn malformed_input_is_a_clean_error() {
    let base = m8();
    let refused = |m: &crate::thread_util::Model, what: &str| {
        let got = detect(&m.input(), DetectLimits::default(), &CancelToken::new());
        assert!(got.is_err(), "{what}: {got:?}");
    };
    let mut m = base.clone();
    m.tri_face.pop();
    refused(&m, "a face index short");
    let mut m = base.clone();
    m.triangles[0][1] = m.positions.len() as u32;
    refused(&m, "a vertex past the end");
    let mut m = base.clone();
    m.triangles[0][1] = m.triangles[0][0];
    refused(&m, "a repeated vertex");
    let mut m = base.clone();
    m.positions[0][2] = f64::NAN;
    refused(&m, "a NaN position");
    let mut m = base.clone();
    m.tri_face[0] = m.faces.len() as u32;
    refused(&m, "a face past the end");
    for bad in [0.0, -1.0, f64::NAN, f64::INFINITY] {
        let mut m = base.clone();
        m.faces[ROOT as usize] = FaceKind::Cylinder { origin: [0.0; 3], axis: [0.0, 0.0, 1.0], radius: bad };
        refused(&m, "a zero, negative or non-finite radius");
    }
    let mut m = base.clone();
    m.faces[CREST as usize] = FaceKind::Cylinder { origin: [0.0; 3], axis: [f64::NAN, 0.0, 1.0], radius: 3.0 };
    refused(&m, "a NaN axis");
    let mut m = base.clone();
    m.faces[CREST as usize] = FaceKind::Cone { origin: [0.0; 3], axis: [0.0, 0.0, 1.0], radius_at_origin: 3.0, half_angle: 2.0 };
    refused(&m, "a cone past 90 degrees");
}

#[test]
fn a_zero_length_cylinder_changes_nothing() {
    let base = one(&m8());
    let mut m = m8();
    m.faces.push(FaceKind::Cylinder { origin: [0.0; 3], axis: [0.0, 0.0, 1.0], radius: 3.4 });
    assert_eq!(one(&m), base, "a coaxial face with no triangles is ignored");
    let empty = crate::thread_util::Model::default();
    assert!(finds(&empty).is_empty(), "an empty mesh has no threads");
}

#[test]
fn non_coaxial_crest_and_root_give_no_find() {
    let mut m = m8();
    m.faces[CREST as usize] = FaceKind::Cylinder { origin: [0.1, 0.0, 0.0], axis: [0.0, 0.0, 1.0], radius: 8.0 / 2.0 - 1.0825 * 1.25 / 2.0 };
    assert!(finds(&m).is_empty());
    let mut m = m8();
    m.faces[CREST as usize] = FaceKind::Cylinder { origin: [0.0; 3], axis: [0.01, 0.0, 1.0], radius: 3.3 };
    assert!(finds(&m).is_empty(), "a tilted crest is another axis line");
}

#[test]
fn a_thread_cut_by_another_feature_is_named() {
    let mut m = m8();
    let foreign = m.faces.len() as u32;
    m.faces.push(FaceKind::Cylinder { origin: [8.0, 0.0, 0.0], axis: [0.0, 0.0, 1.0], radius: 4.7 });
    for (t, f) in m.triangles.iter().zip(m.tri_face.iter_mut()) {
        let c: Vec<f64> = (0..3).map(|i| t.iter().map(|&v| m.positions[v as usize][i]).sum::<f64>() / 3.0).collect();
        if *f == CREST && c[1].atan2(c[0]).abs() < 0.5 && (3.0..9.0).contains(&c[2]) {
            *f = foreign;
        }
    }
    let f = one(&m);
    assert!(f.causes.contains(&ThreadCause::NotFullCircle), "{:?}", f.causes);
    assert!(f.causes.contains(&ThreadCause::EndNotBuildable), "{:?}", f.causes);
    assert!(f.end_faces.contains(&foreign));
}

#[test]
fn an_unreadable_profile_is_named() {
    let mut m = m8();
    // One flank face is labelled as root: one root chain and one crest chain.
    for f in &mut m.tri_face {
        if *f == FLANK_B {
            *f = ROOT;
        }
    }
    let f = one(&m);
    assert_eq!(f.causes, vec![ThreadCause::ProfileUnread]);
    assert!(f.helix.is_none());
}

#[test]
fn a_branching_chain_is_named() {
    let mut m = m8();
    // One crest triangle in the middle relabelled as a flank: a chain vertex
    // then has more than two chain sides.
    let pick = (0..m.triangles.len()).find(|&i| {
        let t = m.triangles[i];
        let z = t.iter().map(|&v| m.positions[v as usize][2]).sum::<f64>() / 3.0;
        m.tri_face[i] == CREST && (7.0..9.0).contains(&z)
    });
    m.tri_face[pick.expect("a crest triangle near z 8")] = FLANK_B;
    let f = one(&m);
    assert!(f.causes.contains(&ThreadCause::ProfileUnread), "{:?}", f.causes);
    assert!(f.helix.is_none());
}

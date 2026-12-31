//! The end readings of the thread detector (#6374 S2): an open flat end, a
//! floor, a drill point, a chamfer, a coaxial bore, a step to a narrower
//! bore and a sloped end. Some cases declare another surface for the same
//! end triangles: the reading follows the declared B-rep surface.

use camcraft_kernel::thread_detect::{EndKind, FaceKind, ThreadCause};

use crate::one;
use crate::thread_util::{BOTTOM, OUTER, ROOT, Spec, thread};

fn m8() -> crate::thread_util::Model {
    thread(&Spec::iso(8.0, 1.25, 16.0))
}

#[test]
fn a_flat_floor_reads_as_a_blind_thread() {
    let mut s = Spec::iso(8.0, 1.25, 16.0);
    s.floor = true;
    let f = one(&thread(&s));
    assert_eq!(f.ends, [EndKind::Floor, EndKind::Open]);
    assert!(!f.through);
    assert!(f.causes.is_empty(), "{:?}", f.causes);
}

#[test]
fn a_cone_over_the_axis_reads_as_a_drill_point() {
    let mut s = Spec::iso(8.0, 1.25, 16.0);
    s.floor = true;
    let mut m = thread(&s);
    m.faces[BOTTOM as usize] =
        FaceKind::Cone { origin: [0.0; 3], axis: [0.0, 0.0, -1.0], radius_at_origin: 0.0, half_angle: 1.03 };
    let f = one(&m);
    assert_eq!(f.ends[0], EndKind::DrillPoint);
    assert!(!f.through);
}

#[test]
fn an_outward_coaxial_cone_reads_as_a_chamfer() {
    let mut m = m8();
    m.faces[BOTTOM as usize] =
        FaceKind::Cone { origin: [0.0; 3], axis: [0.0, 0.0, 1.0], radius_at_origin: 3.4, half_angle: -0.785 };
    let f = one(&m);
    assert_eq!(f.ends, [EndKind::Chamfer, EndKind::Open]);
    assert!(f.through, "a chamfer is an open end");
}

#[test]
fn a_coaxial_cylinder_reads_as_a_bore() {
    let mut m = m8();
    m.faces[BOTTOM as usize] = FaceKind::Cylinder { origin: [0.0; 3], axis: [0.0, 0.0, 1.0], radius: 3.0 };
    let f = one(&m);
    assert_eq!(f.ends[0], EndKind::Bore);
    assert!(!f.through);
}

#[test]
fn a_ring_next_to_a_narrower_bore_reads_as_a_step() {
    let mut m = m8();
    // The outer wall touches both end rings; declared narrower than the crest.
    m.faces[OUTER as usize] = FaceKind::Cylinder { origin: [0.0; 3], axis: [0.0, 0.0, 1.0], radius: 2.0 };
    let f = one(&m);
    assert_eq!(f.ends, [EndKind::StepToBore, EndKind::StepToBore]);
    assert!(!f.through);
}

#[test]
fn a_sloped_or_foreign_end_cannot_be_built() {
    let mut m = m8();
    m.faces[BOTTOM as usize] = FaceKind::Plane { origin: [0.0; 3], normal: [0.2, 0.0, -1.0] };
    let f = one(&m);
    assert_eq!(f.ends[0], EndKind::General);
    assert_eq!(f.causes, vec![ThreadCause::EndNotBuildable]);
    let mut m = m8();
    m.faces[BOTTOM as usize] = FaceKind::Spline;
    let f = one(&m);
    assert_eq!(f.ends[0], EndKind::General);
    assert_eq!(f.thread_faces, vec![3, 4, 5, 6], "a spline off the crest-root band is no flank");
    let mut m = m8();
    m.faces[BOTTOM as usize] = FaceKind::Cylinder { origin: [1.0, 0.0, 0.0], axis: [0.0, 0.0, 1.0], radius: 3.0 };
    assert_eq!(one(&m).ends[0], EndKind::General, "a cylinder off the axis");
}

#[test]
fn a_plane_a_little_off_square_is_still_flat() {
    let mut m = m8();
    m.faces[BOTTOM as usize] = FaceKind::Plane { origin: [0.0; 3], normal: [0.005, 0.0, -1.0] };
    assert_eq!(one(&m).ends[0], EndKind::Open, "0.29 degrees is inside the 0.5 degree window");
}

#[test]
fn a_coaxial_bore_at_a_flank_end_stays_an_end_face() {
    let mut m = m8();
    // The root above z 15 becomes a narrow coaxial bore face: a third
    // concave cluster with few flank sides.
    let bore = m.faces.len() as u32;
    m.faces.push(FaceKind::Cylinder { origin: [0.0; 3], axis: [0.0, 0.0, 1.0], radius: 3.0 });
    for (t, f) in m.triangles.iter().zip(m.tri_face.iter_mut()) {
        let z = t.iter().map(|&v| m.positions[v as usize][2]).sum::<f64>() / 3.0;
        if *f == ROOT && z > 15.0 {
            *f = bore;
        }
    }
    let f = one(&m);
    assert_eq!((f.major_mm, f.minor_mm), (8.0, 8.0 - 1.0825 * 1.25));
    // The top ring now borders a coaxial bore under the crest: a step.
    assert_eq!(f.ends[1], EndKind::StepToBore);
    assert!(!f.through);
    assert!(f.end_faces.contains(&bore));
}

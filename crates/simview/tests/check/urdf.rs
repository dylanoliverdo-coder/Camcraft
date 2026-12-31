//! #3641: `camcraft-sim check` on a `.mch` that states a URDF machine
//! model (`kinematics.default.urdf`). The machine-part collision is
//! judged on the posed URDF bodies (never "on a generated model"); a
//! move past a URDF joint `<limit>` fails with its NC line while the
//! `.mch` travel stays the program limit; a missing or bad URDF or mesh
//! refuses with exit 1 and never falls back to a generated model; a
//! `.mch` with no `urdf` block keeps the generated model.
//!
//! Gate map: covers camcraft-simview src/check.
//!
//! Provenance: our own invented gantry (`urdf_mill`); the URDF XML
//! specification is public (wiki.ros.org/urdf/XML).

use super::urdf_mill::{binary_stl, box_tris, mch, Mill, URDF, URDF_BLOCK};
use super::{at, check, program, text, tmp, STOCK, TOOLS};

/// Run the check of `extra` (see [`program`]) on the machine `m`. The tool
/// is 70 mm long (#9060): work Z0 has the spindle nose at machine Z50.
fn run(m: &Mill, name: &str, extra: &str, stock: &str, more: &[&str]) -> (Option<i32>, String) {
    let nc = tmp(name, &program(extra));
    let (post, mch) = (at("assets/posts/fanuc.cps"), m.path("mill.mch"));
    let mut args = vec![nc.as_str(), "--post", &post, "--machine", &mch, "--stock", stock, "--tools", TOOLS, "--wcs", "G54=0,0,-20"];
    args.extend_from_slice(more);
    let o = check(&args);
    (o.status.code(), text(&o))
}

#[test]
fn check_fails_a_urdf_machine_collision_without_the_generated_tag() {
    // Line 12 feeds to work Z-60: the nose at machine Z-10. The
    // spindle mesh (nose at machine Z) enters the bed, whose top is Z-5.
    let m = Mill::new("crash");
    let (code, out) = run(&m, "urdf-crash.nc", "G1 Z-60. F300.\n", "-40,-20,-80,40,20,0", &[]);
    assert_eq!(code, Some(2), "{out}");
    assert!(
        out.contains("FAIL        machine model: line 12: the body of link spindle meets link bed at machine X30.000 Y0.000 Z-"),
        "{out}"
    );
    assert!(out.contains("(judged on a URDF machine model)"), "{out}");
    assert!(!out.contains("generated model"), "a URDF machine is never judged on a generated model:\n{out}");
    assert!(!out.contains("machine model: line 11"), "the cut at Z-2 is clear:\n{out}");
    // The .mch Z travel (-100..400) holds work Z-60: only the URDF bodies meet.
    assert!(out.contains("PASS        machine limits: "), "{out}");
}

#[test]
fn check_passes_a_urdf_machine_with_the_urdf_tag() {
    let m = Mill::new("pass");
    let (code, out) = run(&m, "urdf-pass.nc", "", STOCK, &["--start", "-30,0,100", "--no-fixture"]);
    assert_eq!(code, Some(0), "{out}");
    assert!(out.contains("PASS        machine model: 5 moves: the spindle side clears the work side (judged on a URDF machine model)"), "{out}");
    assert!(out.contains("PASS        mechanical limits: 5 moves: "), "{out}");
    assert!(!out.contains("generated model"), "{out}");
}

#[test]
fn check_fails_a_move_past_a_urdf_joint_limit_inside_the_mch_travel() {
    // Line 13 rapids to X270: inside the .mch X travel -300..300, past
    // the URDF stop of x_rail at 250 mm.
    let m = Mill::new("stop");
    let (code, out) = run(&m, "urdf-stop.nc", "G0 Z10.\nG0 X270.\n", STOCK, &[]);
    assert_eq!(code, Some(2), "{out}");
    assert!(
        out.contains(
            "FAIL        mechanical limits: line 13: axis X (URDF joint x_rail): the joint value 270 mm is past the mechanical limit -250..250 mm"
        ),
        "{out}"
    );
    assert_eq!(out.lines().filter(|l| l.starts_with("FAIL ")).count(), 1, "only the URDF stop fails:\n{out}");
    // The .mch travel stays the program limit, and the disagreement is a note.
    assert!(out.contains("PASS        machine limits: "), "{out}");
    assert!(
        out.contains("note        machine model: axis X (URDF joint x_rail): the URDF <limit> span 500 mm disagrees with the machine-file travel span 600 mm"),
        "{out}"
    );
    assert!(!out.contains("axis Y (URDF joint") && !out.contains("axis Z (URDF joint"), "Y and Z agree with the .mch:\n{out}");
}

#[test]
fn check_names_the_urdf_joint_limits_as_not_judged_without_a_machine_position() {
    let m = Mill::new("no-wcs");
    let nc = tmp("urdf-no-wcs.nc", &program(""));
    let (post, mch) = (at("assets/posts/fanuc.cps"), m.path("mill.mch"));
    let o = check(&[&nc, "--post", &post, "--machine", &mch, "--stock", STOCK, "--tools", TOOLS]);
    let out = text(&o);
    assert_eq!(o.status.code(), Some(3), "{out}");
    assert!(out.contains("NOT JUDGED  mechanical limits: lines 8-12: no machine position is given for G54 (--wcs)"), "{out}");
}

#[test]
fn check_refuses_a_missing_or_bad_urdf_or_mesh_with_exit_1() {
    let missing_urdf = Mill::with("no-urdf", &mch(&URDF_BLOCK.replace("gantry.urdf", "none.urdf")), URDF);
    let missing_mesh = Mill::new("no-mesh");
    missing_mesh.remove("models/spindle.stl");
    let bad_xml = Mill::with("bad-xml", &mch(URDF_BLOCK), &URDF.replace("</robot>", ""));
    let open_mesh = Mill::new("open-mesh");
    // The spindle box with one facet left out: an open surface.
    let open = box_tris([-0.04, -0.04, 0.0], [0.04, 0.04, 0.05]);
    open_mesh.write("models/spindle.stl", &binary_stl(&open[1..]));
    let cases: [(&Mill, &[&str]); 4] = [
        (&missing_urdf, &["machine model: URDF file", "none.urdf", "cannot be read"]),
        (&missing_mesh, &["machine model: URDF link spindle: mesh spindle.stl: the file is missing"]),
        (&bad_xml, &["machine model: "]),
        (&open_mesh, &["machine model: URDF link spindle: mesh spindle.stl"]),
    ];
    for (m, words) in cases {
        let (code, out) = run(m, "urdf-refused.nc", "", STOCK, &[]);
        assert_eq!(code, Some(1), "{out}");
        assert!(out.starts_with("camcraft-sim: machine "), "the refusal names the machine file:\n{out}");
        for w in words {
            assert!(out.contains(w), "the refusal does not name {w:?}:\n{out}");
        }
        assert!(!out.contains("generated model") && !out.contains("PASS") && !out.contains("panicked"), "no fallback:\n{out}");
    }
}

/// Review of #5123 (carried from #5092): a spindle mesh scaled past `MAX_DIM` loaded and
/// reached the check as a non-finite pose. It is refused at load by the link's name, exit 1.
#[test]
fn check_refuses_a_urdf_body_scaled_past_its_range_with_exit_1() {
    let scaled = Mill::with("scaled", &mch(URDF_BLOCK), &URDF.replace("filename=\"spindle.stl\"", "filename=\"spindle.stl\" scale=\"1 1 1e306\""));
    let (code, out) = run(&scaled, "urdf-scaled.nc", "", STOCK, &[]);
    assert_eq!(code, Some(1), "{out}");
    assert!(out.contains("machine model: URDF link spindle: the body reaches"), "{out}");
    assert!(!out.contains("NOT JUDGED") && !out.contains("PASS") && !out.contains("panicked"), "{out}");
}

#[test]
fn check_keeps_the_generated_model_for_a_mch_without_urdf() {
    // The same machine with no urdf block: the URDF and mesh files are
    // beside it but are not read.
    let m = Mill::with("no-block", &mch(""), URDF);
    let (code, out) = run(&m, "urdf-no-block.nc", "", STOCK, &["--start", "-30,0,100"]);
    assert_ne!(code, Some(1), "{out}");
    assert!(out.contains("(judged on a generated model)"), "{out}");
    assert!(!out.contains("URDF"), "{out}");
    assert!(!out.contains("mechanical limits"), "only a URDF model has mechanical limits:\n{out}");
}

#[test]
fn check_names_the_model_as_not_judged_when_the_urdf_states_no_tool_link() {
    let block = URDF_BLOCK.replace(r#""tool_link": "spindle", "#, "");
    let m = Mill::with("no-tool-link", &mch(&block), URDF);
    let (code, out) = run(&m, "urdf-no-tool.nc", "", STOCK, &[]);
    assert_eq!(code, Some(3), "{out}");
    assert!(
        out.contains("NOT JUDGED  machine model: mill.mch: the urdf block states no tool_link: the spindle side of the URDF model is not known"),
        "{out}"
    );
    assert!(!out.contains("generated model"), "{out}");
}

#[test]
fn check_fails_an_arc_whose_bulge_passes_a_urdf_joint_limit() {
    // Review of #5123, request 1. Line 14 is a half circle of radius 10
    // about X240.3 Y0: both ends are at X240.3, but the arc reaches
    // X250.3 at Y0, past the URDF stop of x_rail at 250 mm. Its chords
    // stop short of that point, so the arc's own extreme must be judged.
    let m = Mill::new("arc-stop");
    let (code, out) = run(&m, "urdf-arc-stop.nc", "G0 Z10.\nG0 X240.3 Y-10.\nG3 X240.3 Y10. I0. J10. F300.\n", STOCK, &[]);
    assert_eq!(code, Some(2), "{out}");
    assert!(
        out.contains(
            "FAIL        mechanical limits: line 14: axis X (URDF joint x_rail): the joint value 250.3 mm is past the mechanical limit -250..250 mm (at machine X250.300 Y0.000 Z60.000)"
        ),
        "{out}"
    );
    assert!(!out.contains("mechanical limits: line 13"), "the arc's start is inside the stop:\n{out}");
}

/// The fixture URDF with the bed's collision box `size` (m) at `xyz` (m).
fn small_bed(size: &str, xyz: &str) -> String {
    URDF.replace(
        r#"<origin xyz="0 0 -0.03"/><geometry><box size="0.8 0.5 0.05"/></geometry>"#,
        &format!(r#"<origin xyz="{xyz}"/><geometry><box size="{size}"/></geometry>"#),
    )
}

#[test]
fn check_fails_a_urdf_collision_between_two_poses_of_a_move() {
    // Review of #5123, request 2. A 0.1 mm bed cube at machine X0 Y0
    // Z60 and a 0.1 mm spindle cube about the spindle origin. Line 16
    // feeds from work X-1 to X1 at Z10 (machine Z60): both ends are
    // clear, and the spindle crosses the bed cube at X0.
    let m = Mill::with("between", &mch(URDF_BLOCK), &small_bed("0.0001 0.0001 0.0001", "0 0 0.06"));
    m.write("models/spindle.stl", &binary_stl(&box_tris([-0.00005; 3], [0.00005; 3])));
    let extra = "G0 Z10.\nG0 Y5.\nG0 X-1.\nG0 Y0.\nG1 X1. F300.\n";
    let (code, out) = run(&m, "urdf-between.nc", extra, STOCK, &["--start", "-30,0,100"]);
    assert_eq!(code, Some(2), "{out}");
    assert!(out.contains("FAIL        machine model: line 16: the body of link spindle meets link bed at machine X-0.0"), "{out}");
    assert_eq!(out.lines().filter(|l| l.starts_with("FAIL ")).count(), 1, "only line 16 crosses the bed cube:\n{out}");
}

/// A closed U of three boxes (m): the arms at X -0.05..-0.03 and
/// 0.03..0.05 for Y -0.03..0.05, joined by a base at Y -0.05..-0.03;
/// Z 0..0.05. The notch between the arms is open toward +Y.
fn u_tris() -> Vec<super::urdf_mill::Tri> {
    let mut t = box_tris([-0.05, -0.03, 0.0], [-0.03, 0.05, 0.05]);
    t.extend(box_tris([0.03, -0.03, 0.0], [0.05, 0.05, 0.05]));
    t.extend(box_tris([-0.05, -0.05, 0.0], [0.05, -0.03, 0.05]));
    t
}

#[test]
fn check_does_not_fail_a_body_inside_the_clear_notch_of_a_concave_mesh() {
    // Review of #5123, request 3. A U-shaped spindle at machine Z60
    // holds a 10 mm bed cube at machine X0 Y0 Z85 in its notch, 25 mm
    // clear of each wall, while it feeds X0 to X0.1. Its convex hull
    // meets the cube; the mesh does not. The check must not fail it.
    let m = Mill::with("notch", &mch(URDF_BLOCK), &small_bed("0.01 0.01 0.01", "0 0 0.085"));
    m.write("models/spindle.stl", &binary_stl(&u_tris()));
    let nc = tmp(
        "urdf-notch.nc",
        "%\nO0100 (TEST)\nG21\nG90 G17 G94 G54 G40 G49 G80\nT1 M6\nG43 H1\nS8000 M3\nG0 X0. Y0. Z10.\nG1 X0.1 F300.\nM5\nM30\n%\n",
    );
    let (post, mch) = (at("assets/posts/fanuc.cps"), m.path("mill.mch"));
    let o = check(&[&nc, "--post", &post, "--machine", &mch, "--stock", STOCK, "--tools", TOOLS, "--wcs", "G54=0,0,-20", "--start", "0,0,10"]);
    let out = text(&o);
    assert!(!out.lines().any(|l| l.starts_with("FAIL ") && l.contains("machine model")), "no material contact:\n{out}");
    assert!(
        out.contains("NOT JUDGED  machine model: line 9: link spindle is not convex and its convex hull meets link bed: the contact is not judged"),
        "{out}"
    );
    assert_eq!(o.status.code(), Some(3), "{out}");
}

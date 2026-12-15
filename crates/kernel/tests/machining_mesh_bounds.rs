//! Pinning tests for #1029: projected spline/revolved deviation, the
//! spline_revolved.step fixture, and continuous between-sample sag bounds.
//! Provenance: our own test design; fixtures are the repo's own.
//!
//! Gate map (M12.1): covers camcraft_kernel::machining_mesh,
//! camcraft_kernel::mesh_bound, camcraft_kernel::mesh_bound_blossom,
//! camcraft_kernel::mesh_bound_spline, camcraft_kernel::mesh_deviation,
//! camcraft_kernel::mesh_sweep.

use std::path::PathBuf;

use camcraft_kernel::machining_mesh::machining_mesh;
use camcraft_kernel::mesh_deviation;
use camcraft_kernel::solidcore_impl::SolidcoreKernel;
use camcraft_kernel::solidcore_step::{StepSolid, import_step};
use solidcore::Vec3 as EvalVec3;
use solidcore::eval::plan::EvalSurface;
use solidcore::kernel::CancelToken;
use solidcore_record::Vec3;
use solidcore_record::brep::{Curve, Surface};
use solidcore_tess::{FacePlan, MeshTolerance, TessPlan};

const TOL: f64 = 0.005;

/// The parallel sweep's gated figure for `spline_revolved.step` at
/// [`TOL`] (see the multi-face verdict pin below).
const GOLDEN_GATED: f64 = 5.5873687815301025e-3;

fn solid(file: &str) -> StepSolid {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../testdata/models").join(file);
    let bytes = std::fs::read(&path).unwrap_or_default();
    let mut k = SolidcoreKernel::default();
    let mut import = import_step(&mut k, &bytes, &CancelToken::new())
        .unwrap_or_else(|e| panic!("{file}: {e}"));
    assert_eq!(import.solids.len(), 1, "{file}: one solid expected");
    import.solids.remove(0)
}

fn plane_frame(surface: &Surface) -> ([f64; 3], [f64; 3], [f64; 3]) {
    match surface {
        Surface::Plane { origin, u_axis, v_axis } => (*origin, *u_axis, *v_axis),
        Surface::PlaneThrough { origin, u_point, v_point } => (
            *origin,
            [0, 1, 2].map(|i| u_point[i] - origin[i]),
            [0, 1, 2].map(|i| v_point[i] - origin[i]),
        ),
        other => panic!("expected planar box face, got {other:?}"),
    }
}

fn plane_eval(origin: [f64; 3], du: [f64; 3], dv: [f64; 3], u: f64, v: f64) -> [f64; 3] {
    [0, 1, 2].map(|i| origin[i] + du[i] * u + dv[i] * v)
}

/// Pin (Item 2): clean-room STEP fixture with a spline top dome and a
/// PlacedRevolution outer wall imports cleanly and meshes within tolerance.
/// #6304: from solidcore 3e0426aa the reader keeps the dome exact, as the
/// revolution of its spline profile. The earlier reader made it a
/// RationalSpline surface. Both curved faces are now revolutions of spline
/// profiles.
#[test]
fn spline_and_revolved_step_fixture_meshes_within_tolerance() {
    let s = solid("spline_revolved.step");
    let spline_revolutions = s
        .record
        .faces
        .iter()
        .filter(|f| {
            matches!(&f.surface, Surface::PlacedRevolution { profile, .. }
                if matches!(**profile, Curve::Spline { .. } | Curve::RationalSpline { .. }))
        })
        .count();
    assert_eq!(spline_revolutions, 2, "the dome and the outer wall are revolutions of spline profiles");

    let m = machining_mesh(&s, TOL, &CancelToken::new())
        .expect("spline_revolved.step must mesh within 0.005 mm");
    assert_eq!(m.report.open_sides, 0);
    assert!(m.report.deviation.largest() <= TOL, "{:?}", m.report.deviation);
    assert_eq!(m.report.faces, 6);

    let m01 = machining_mesh(&s, 0.01, &CancelToken::new())
        .expect("spline_revolved.step at 0.01 mm must pass under projection");
    assert!(m01.report.deviation.parametric > 0.01, "{:?}", m01.report.deviation);
    assert!(m01.report.deviation.largest() <= 0.01, "{:?}", m01.report.deviation);
}

/// Pin (Item 2): non-uniform parameter speed on a flat B-spline face leaves the
/// mesh lying exactly on the surface (0 projected error) while linear (u, v)
/// interpolation over-reads parametric distance past tolerance.
#[test]
fn non_uniform_spline_parametric_overread_passes_under_projection() {
    let mut s = solid("box.step");
    let face = &mut s.record.faces[0];
    let (origin, du, dv) = plane_frame(&face.surface);
    let [[u0, u1], [v0, v1]] = face.domain;
    let u_mid = u0 + 0.15 * (u1 - u0);
    let p = |u: f64, v: f64| plane_eval(origin, du, dv, u, v);
    face.surface = Surface::Spline {
        u_knots: vec![u0, u0, u0, u1, u1, u1],
        v_knots: vec![v0, v0, v1, v1],
        points: vec![vec![p(u0, v0), p(u0, v1)], vec![p(u_mid, v0), p(u_mid, v1)], vec![p(u1, v0), p(u1, v1)]],
    };
    let (plan, _) = solidcore_tess::plan(&s.record, &MeshTolerance::chord(TOL), 1.8)
        .expect("non-uniform planar spline must plan");
    let d = mesh_deviation::measure(&plan, &s.record, &CancelToken::new())
        .expect("measure must succeed");
    assert!(d.parametric > 0.1, "must provoke parametric over-read > 0.1 mm, got {}", d.parametric);
    assert!(d.largest() <= TOL, "projected distance must pass <= {TOL}, got {d:?}");
    let m = machining_mesh(&s, TOL, &CancelToken::new())
        .expect("non-uniform exact spline face must not false-refuse");
    assert!(m.report.deviation.largest() <= TOL);
}

/// Pin (Item 3): a curved sphere triangle whose 15 barycentric samples (i/4, j/4)
/// all lie inside tolerance, while the surface peaks past tolerance between those
/// samples, MUST be refused (not falsely passed by the 15-point lower bound).
#[test]
fn between_sample_sag_past_tolerance_is_refused() {
    let r_sph = 48.5_f64;
    let z_tri = r_sph - 0.0054_f64;
    let verts = [0_usize, 1, 2].map(|k| {
        let th = k as f64 * std::f64::consts::TAU / 3.0;
        Vec3::new(th.cos(), th.sin(), z_tri)
    });
    let mut sphere_record = solid("box.step").record;
    sphere_record.faces.truncate(1);
    sphere_record.faces[0].surface = Surface::Sphere {
        frame: solidcore_record::brep::Frame { origin: [0.0; 3], x_axis: [1.0, 0.0, 0.0], y_axis: [0.0, 1.0, 0.0] },
        radius: r_sph,
    };
    let sph_plan = TessPlan {
        surfaces: vec![EvalSurface::Plane {
            origin: EvalVec3::new(0.0, 0.0, z_tri),
            du: EvalVec3::new(1.0, 0.0, 0.0),
            dv: EvalVec3::new(0.0, 1.0, 0.0),
        }],
        faces: vec![FacePlan {
            face: 0,
            surface: Some(0),
            uv: verts.map(|p| [p.x, p.y]).to_vec(),
            fixed: verts.to_vec(),
            normals: Vec::new(),
            flip: false,
            triangles: vec![[0, 1, 2]],
            poles: Vec::new(),
        }],
        edges: Vec::new(),
        edge_faces: Vec::new(),
    };
    let dsph = mesh_deviation::measure(&sph_plan, &sphere_record, &CancelToken::new())
        .expect("sphere test case must measure cleanly");
    assert!(dsph.largest() > TOL, "0.0054 mm sag at centroid must exceed {TOL}, got {dsph:?}");
}

/// Pin (Item 3): a cubic B-spline bump whose 15 barycentric samples (i/4, j/4)
/// all have z = 0 while u = 0.125 peaks > 0.01 mm MUST exceed TOL.
#[test]
fn between_sample_spline_sag_past_tolerance_is_refused() {
    let u_knots = vec![0.0, 0.0, 0.0, 0.0, 0.125, 0.25, 0.25, 1.0, 1.0, 1.0, 1.0];
    let v_knots = vec![0.0, 0.0, 1.0, 1.0];
    let n_u = 7;
    let greville: Vec<f64> = (0..n_u).map(|i| (u_knots[i + 1] + u_knots[i + 2] + u_knots[i + 3]) / 3.0).collect();
    let ctrl_pts: Vec<Vec<[f64; 3]>> = (0..n_u)
        .map(|i| {
            let z = if i == 2 { 0.08 } else { 0.0 };
            vec![[greville[i], 0.0, z], [greville[i], 1.0, z]]
        })
        .collect();
    let ctrl_ref = &ctrl_pts;
    let eval_ctrl: Vec<[f64; 4]> = (0..2)
        .flat_map(|j| (0..n_u).map(move |i| [ctrl_ref[i][j][0], ctrl_ref[i][j][1], ctrl_ref[i][j][2], 1.0]))
        .collect();
    let mut spline_record = solid("box.step").record;
    spline_record.faces.truncate(1);
    spline_record.faces[0].surface = Surface::Spline { u_knots: u_knots.clone(), v_knots: v_knots.clone(), points: ctrl_pts };
    spline_record.faces[0].domain = [[0.0, 1.0], [0.0, 1.0]];
    let spl_plan = TessPlan {
        surfaces: vec![EvalSurface::nurbs([3, 1], [u_knots, v_knots], [n_u, 2], eval_ctrl)],
        faces: vec![FacePlan {
            face: 0,
            surface: Some(0),
            uv: vec![[0.0, 0.0], [1.0, 0.0], [0.0, 1.0]],
            fixed: vec![Vec3::new(0.0, 0.0, 0.0), Vec3::new(1.0, 0.0, 0.0), Vec3::new(0.0, 1.0, 0.0)],
            normals: Vec::new(),
            flip: false,
            triangles: vec![[0, 1, 2]],
            poles: Vec::new(),
        }],
        edges: Vec::new(),
        edge_faces: Vec::new(),
    };
    let dspl = mesh_deviation::measure(&spl_plan, &spline_record, &CancelToken::new())
        .expect("spline test case must measure cleanly");
    assert!(dspl.largest() > TOL, "spline bump > 0.01 mm at u=0.125 must exceed {TOL}, got {dspl:?}");
}

/// Pin (#2903 item 1, #2904 review): a planned face with triangles but no
/// surface to evaluate is refused by name, never measured as zero. Two ways
/// in: the plan gives no surface, or names one past its surface list. The
/// planner gives neither for a STEP solid that we can write by hand, so the
/// plan of `box.step` is edited after planning.
#[test]
fn a_face_with_no_surface_to_measure_is_refused_by_name() {
    use camcraft_kernel::machining_mesh::MeshRefusal;
    use camcraft_kernel::mesh_deviation::Unmeasured;
    let s = solid("box.step");
    let (plan, _) = solidcore_tess::plan(&s.record, &MeshTolerance::chord(TOL), 1.8).expect("box.step plans");
    mesh_deviation::measure(&plan, &s.record, &CancelToken::new()).expect("the plan as made is measured");
    let face = plan.faces.iter().position(|f| !f.triangles.is_empty()).expect("a face with triangles");
    let id = plan.faces[face].face;
    for surface in [None, Some(u32::try_from(plan.surfaces.len()).expect("surface count"))] {
        let mut bad = plan.clone();
        bad.faces[face].surface = surface;
        let err = mesh_deviation::measure(&bad, &s.record, &CancelToken::new())
            .expect_err("a face with no surface must not measure");
        assert_eq!(err, Unmeasured::NoSurface { face: id }, "surface {surface:?}");
        let refusal = MeshRefusal::Unmeasured(err).to_string();
        assert!(refusal.contains("deviation not measurable") && refusal.contains("NoSurface"), "{refusal}");
    }
}

/// Pin (#4200 review): the parallel sweep's verdict for a multi-face
/// in-tree fixture is the serial one, every run. `spline_revolved.step`
/// (six faces: a spline top dome, a revolved wall, planes) plans at
/// [`TOL`] and measures in full (the parallel sweep, faces over the
/// sweep pool). The same plan is measured again face by face, each face
/// alone: a one-face plan never starts pool work, so it sweeps on the
/// calling thread with the full budget, as the serial sweep granted it.
/// The fold here is `measure_inner`'s own fold. The parallel figures,
/// the serial fold, and the recorded golden (samples, gated,
/// worst_face) must all agree: the parallel verdict is the serial one
/// and it does not move run to run.
#[test]
fn the_parallel_sweep_of_a_multi_face_fixture_is_the_serial_verdict() {
    let s = solid("spline_revolved.step");
    let (plan, _) = solidcore_tess::plan(&s.record, &MeshTolerance::chord(TOL), 1.8)
        .expect("spline_revolved.step plans");
    assert!(plan.faces.len() > 1, "multi-face fixture: {} faces", plan.faces.len());
    let stop = CancelToken::new();
    let par = mesh_deviation::measure(&plan, &s.record, &stop).expect("the plan measures in full");
    // Each face alone on the calling thread, in plan order.
    let (mut gated, mut samples) = (0.0_f64, 0usize);
    let mut worst = (0.0_f64, None);
    for f in &plan.faces {
        if f.triangles.is_empty() {
            continue;
        }
        let alone = TessPlan {
            surfaces: f.surface.map(|k| plan.surfaces[k as usize].clone()).into_iter().collect(),
            faces: vec![FacePlan { surface: Some(0), ..f.clone() }],
            ..TessPlan::default()
        };
        let d = mesh_deviation::measure(&alone, &s.record, &stop).expect("one face measures");
        assert_eq!(d.worst_face, Some(f.face), "the lone face names itself");
        gated = gated.max(d.gated);
        samples = samples.saturating_add(d.samples);
        if d.gated > worst.0 || worst.1.is_none() {
            worst = (d.gated, Some(f.face));
        }
    }
    assert_eq!(par.samples, samples, "samples: parallel vs serial fold");
    assert_eq!(par.gated, gated, "gated: parallel vs serial fold");
    assert_eq!(par.worst_face, worst.1, "worst_face: parallel vs serial fold");
    assert!(par.gated > 0.0, "the fixture's gates are measured, not exact zeros");
    // The golden: the parallel sweep's figures, recorded. A change here
    // is a changed verdict or a changed plan - re-triage before editing.
    println!("spline_revolved @ {TOL}: samples={} gated={:.17e} worst_face={:?}", par.samples, par.gated, par.worst_face);
    // #6304: 101841 before solidcore 3e0426aa, which reads the dome as a
    // revolution of its spline profile. The gated figure and the worst
    // face did not move.
    assert_eq!(par.samples, 102300, "samples golden");
    assert_eq!(par.worst_face, Some(2), "worst_face golden");
    // A relative tolerance, not an exact equality: the figure crosses
    // trigonometric evaluations, whose last bits can differ between
    // platforms. The parallel-versus-serial asserts above stay exact.
    let drift = (par.gated - GOLDEN_GATED).abs();
    assert!(
        drift <= GOLDEN_GATED.abs() * 1e-9,
        "gated golden {} vs {} (drift {drift:e})",
        par.gated,
        GOLDEN_GATED
    );
}

/// The probe path on the same multi-face fixture: a tolerance the
/// fixture's own bound trips makes the probe stop with a partial figure
/// that trips the acceptance expression, and a tolerance no face can
/// reach gives the full sweep's figure exactly (a probe that never stops
/// is byte-identical to [`mesh_deviation::measure_within`], the same
/// refinement rule).
#[test]
fn the_multi_face_probe_stops_on_a_trip_and_matches_the_full_sweep_on_a_pass() {
    let s = solid("spline_revolved.step");
    let (plan, _) = solidcore_tess::plan(&s.record, &MeshTolerance::chord(TOL), 1.8)
        .expect("spline_revolved.step plans");
    let stop = CancelToken::new();
    let snap = camcraft_kernel::mesh_weld::SNAP_MOVE_MM;
    let trip_tol = GOLDEN_GATED * 0.5;
    let stopped = mesh_deviation::measure_probe(&plan, &s.record, trip_tol, snap, &stop)
        .expect("a stopped probe hands back its partial figure");
    assert!(
        mesh_deviation::probe_is_over(stopped.largest(), trip_tol, snap),
        "the partial figure must trip the acceptance expression: {:?}",
        stopped
    );
    // A tolerance past every bound of the fixture: the probe never stops
    // and must hand back the full sweep's figure, byte for byte.
    let pass_tol = 1.0;
    let full = mesh_deviation::measure_within(&plan, &s.record, pass_tol, &stop)
        .expect("the full sweep measures every face");
    let passed = mesh_deviation::measure_probe(&plan, &s.record, pass_tol, snap, &stop)
        .expect("a probe that never stops measures in full");
    assert_eq!(passed, full, "a probe that never stops is the full sweep");
}

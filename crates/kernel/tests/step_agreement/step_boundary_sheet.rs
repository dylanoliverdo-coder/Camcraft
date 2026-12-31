//! #2903 item 2 at the kernel: every boundary of a read STEP face lies on
//! its own sheet of the face's surface, and a pcurve put on another part
//! of the surface is refused by the reader's record check. The kernel's own
//! pcurves (KernelTrims) are pinned by
//! `solidcore_trims::checks::tests::a_made_pcurve_on_another_sheet_of_a_fold_is_refused_by_name`.
//! The record check is solidcore-ops `record_check::agreement`, which the
//! STEP reader runs on every solid it builds (solidcore-step
//! `assembly.rs`, at the commit pinned in Cargo.toml). It lifts each
//! pcurve at the start, middle and end of its edge; the positive pin here
//! lifts at 33 points.
//! Fixtures (the repo's own): `twisted_flank.step` (a twisted B-spline
//! flank, #2780), `spline_revolved.step` (a revolved wall, a spline dome),
//! `fillet_corner.step` (its pcurves through KernelTrims).
//! Provenance: our own test design over the public solidcore API.
//!
//! Gate map (#2903): covers camcraft_kernel::solidcore_step (import_step),
//! camcraft_kernel::solidcore_trims.

use std::path::PathBuf;

use camcraft_kernel::solidcore_impl::SolidcoreKernel;
use camcraft_kernel::solidcore_step::import_step;
use solidcore::eval::{CurveEval, SurfaceEval};
use solidcore::kernel::CancelToken;
use solidcore_ops::record_check::{Problem, Record, agreement};
use solidcore_record::brep::{Brep, Curve2, Loop, Surface};

const FIXTURES: [&str; 3] = ["twisted_flank.step", "spline_revolved.step", "fillet_corner.step"];

/// Lift points per edge use, ends included.
const DENSE: usize = 33;

fn records(file: &str) -> Vec<Brep> {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../testdata/models").join(file);
    let bytes = std::fs::read(&path).unwrap_or_else(|e| panic!("{file}: {e}"));
    let import = import_step(&mut SolidcoreKernel::default(), &bytes, &CancelToken::new())
        .unwrap_or_else(|e| panic!("{file} reads: {e}"));
    assert!(!import.solids.is_empty(), "{file}: a solid");
    import.solids.into_iter().map(|s| s.record).collect()
}

#[test]
fn every_boundary_use_of_a_read_flank_lifts_onto_its_own_edge() {
    for file in FIXTURES {
        for record in records(file) {
            assert_eq!(agreement(&record), Ok(()), "{file}: the record check passes");
            let mut uses = 0;
            for (fi, face) in record.faces.iter().enumerate() {
                let s = solidcore_convert::surface(face.parameters()).unwrap_or_else(|e| panic!("{file} face {fi}: {e}"));
                let on = SurfaceEval::new(&s).unwrap_or_else(|e| panic!("{file} face {fi}: {e}"));
                for l in &face.loops {
                    let Loop::Edges { edges } = l else { continue };
                    for u in edges {
                        let edge = &record.edges[u.edge as usize];
                        let c = solidcore_convert::curve(edge.parameters()).unwrap_or_else(|e| panic!("{file}: {e}"));
                        let curve = CurveEval::new(&c).unwrap_or_else(|e| panic!("{file}: {e}"));
                        let [t0, t1] = edge.interval;
                        for i in 0..DENSE {
                            let t = if i + 1 == DENSE { t1 } else { t0 + (t1 - t0) * (i as f64 / (DENSE - 1) as f64) };
                            let q = solidcore_ops::pcurve::eval(&u.pcurve, t)
                                .unwrap_or_else(|| panic!("{file} face {fi} edge {}: no pcurve point at {t}", u.edge));
                            let lifted = on.point(q).unwrap_or_else(|| panic!("{file} face {fi}: no surface point at {q:?}"));
                            let p = curve.point(t).unwrap_or_else(|| panic!("{file} edge {}: no point at {t}", u.edge));
                            let gap = lifted.distance(p);
                            assert!(
                                gap <= edge.tolerance + 1e-9,
                                "{file} face {fi} edge {}: lifts {gap} mm off its edge at t {t} (tolerance {})",
                                u.edge,
                                edge.tolerance
                            );
                        }
                        uses += 1;
                    }
                }
            }
            assert!(uses > 0, "{file}: edge uses checked");
        }
    }
}

/// `pc` moved by `d` in (u, v).
fn moved(pc: &Curve2, d: [f64; 2]) -> Curve2 {
    match pc {
        Curve2::Spline { knots, points } => Curve2::Spline {
            knots: knots.clone(),
            points: points.iter().map(|p| [p[0] + d[0], p[1] + d[1]]).collect(),
        },
        Curve2::RationalSpline { knots, homogeneous } => Curve2::RationalSpline {
            knots: knots.clone(),
            homogeneous: homogeneous.iter().map(|p| [p[0] + d[0] * p[2], p[1] + d[1] * p[2], p[2]]).collect(),
        },
    }
}

/// The (u, v) box of `pc`'s control points (affine: weights divided out).
fn span(pc: &Curve2) -> [[f64; 2]; 2] {
    let pts: Vec<[f64; 2]> = match pc {
        Curve2::Spline { points, .. } => points.clone(),
        Curve2::RationalSpline { homogeneous, .. } => homogeneous.iter().map(|p| [p[0] / p[2], p[1] / p[2]]).collect(),
    };
    [0, 1].map(|k| {
        let lo = pts.iter().map(|p| p[k]).fold(f64::INFINITY, f64::min);
        let hi = pts.iter().map(|p| p[k]).fold(f64::NEG_INFINITY, f64::max);
        [lo, hi]
    })
}

#[test]
fn a_pcurve_moved_to_another_sheet_is_refused_by_the_record_check() {
    let mut edited = 0;
    for file in ["twisted_flank.step", "spline_revolved.step"] {
        for record in records(file) {
            for (fi, face) in record.faces.iter().enumerate() {
                if matches!(face.surface, Surface::Plane { .. } | Surface::PlaneThrough { .. }) {
                    continue;
                }
                let Some(Loop::Edges { edges }) = face.loops.first() else { continue };
                let Some(first) = edges.first() else { continue };
                // Along the axis the pcurve spans least, a quarter of the
                // face's box toward the box's middle: still inside the box,
                // on another part of the surface.
                let box_ = span(&first.pcurve);
                let k = usize::from(box_[1][1] - box_[1][0] < box_[0][1] - box_[0][0]);
                let [lo, hi] = face.domain[k];
                let mid_pc = 0.5 * (box_[k][0] + box_[k][1]);
                let quarter = 0.25 * (hi - lo) * if mid_pc < 0.5 * (lo + hi) { 1.0 } else { -1.0 };
                let mut d = [0.0; 2];
                d[k] = quarter;
                let shifted = moved(&first.pcurve, d);
                let new_box = span(&shifted);
                assert!(
                    new_box[k][0] >= lo - 1e-12 && new_box[k][1] <= hi + 1e-12,
                    "{file} face {fi}: the moved pcurve stays inside the face's box {:?}: {new_box:?}",
                    face.domain
                );
                let mut bad = record.clone();
                let Loop::Edges { edges } = &mut bad.faces[fi].loops[0] else { unreachable!() };
                edges[0].pcurve = shifted;
                let err = agreement(&bad).expect_err("a pcurve on another part of its surface must be refused");
                assert!(
                    matches!(err.record, Record::Use { face, r#loop: 0, position: 0 } if face as usize == fi),
                    "{file} face {fi}: the moved use is named: {err}"
                );
                match &err.problem {
                    Problem::Off { what, gap, tolerance } => {
                        assert!(what.ends_with("lifts off its edge's curve"), "{file} face {fi}: {err}");
                        assert!(gap > tolerance, "{file} face {fi}: {err}");
                    }
                    other => panic!("{file} face {fi}: the lift-off check refuses it, not {other:?}"),
                }
                edited += 1;
            }
        }
    }
    assert!(edited >= 2, "a flank and a revolved wall were edited: {edited}");
}

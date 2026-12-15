//! #5433: Open boundary contours and picked open 3D edge runs with
//! Control and Wear cutter compensation (G41/G42).
//!
//! Gate map: covers app::operation (contour_open, generate),
//! motion::machining2d (contour_chain, contour_comp_open,
//! contour_run_side), app::posting.
//! Provenance: synthetic block geometry and RS-274 G41/G42/G40.

use super::area_support::*;
use camcraft_app::cl::CompSide;
use camcraft_app::links::{Approach, Compensation, Links};
use camcraft_app::machining2d::Lead;

fn comp_contour(top: f64, bot: f64, lead: Lead, ext: f64, comp: Compensation) -> OpParams {
    let mut p = contour(top, bot, Side::Auto);
    if let OpParams::Contour { lead: l, links, .. } = &mut p {
        *l = lead;
        *links = Links {
            approach: Approach {
                compensation: comp,
                ext_in: ext,
                ext_out: ext,
                ..Approach::DEFAULT
            },
            ..Links::PLANAR
        };
    }
    p
}

#[test]
fn open_boundary_contour_supports_wear_and_control_and_refuses_centerline() {
    let world = block_world();
    let top = top_face(&world, "part", 10.0);
    let north = rim_edge(&world, |q| (q[1] - 20.0).abs() < 1e-9);
    let area = AreaControls {
        extension: 2.0,
        open: Some(OpenBoundary { picks: pick("part", north.clone()), side: ChainSide::Outside }),
        ..Default::default()
    };

    for comp in [Compensation::Wear, Compensation::Control] {
        for (lead, ext) in [
            (Lead::Perpendicular { length: R }, 0.0),
            (Lead::Linear { length: R }, 0.0),
            (Lead::Arc { radius: 4.0 }, R),
        ] {
            let (t, warns) = run(&world, &op(sel("part", top.clone()), comp_contour(10.0, 5.0, lead, ext, comp), area.clone()))
                .expect("compensated open boundary");
            assert_eq!(warns, 0, "{comp:?} {lead:?}: {:?}", t.notes);
            assert!(!t.comps.is_empty(), "{comp:?} {lead:?}: expected spans");
            assert!(t.comps.iter().all(|c| c.is_sane(&t.moves) && c.side == CompSide::Left && c.wear == (comp == Compensation::Wear)));
        }
    }

    // Containment::On with zero offset sits on the boundary centerline and refuses comp.
    let on_area = AreaControls {
        containment: Some(Containment::On),
        open: Some(OpenBoundary { picks: pick("part", north), side: ChainSide::Outside }),
        ..Default::default()
    };
    let err = run(&world, &op(sel("part", top), comp_contour(10.0, 5.0, Lead::Perpendicular { length: 5.0 }, 0.0, Compensation::Wear), on_area))
        .expect_err("on-centerline open boundary refuses comp");
    assert!(err.contains("needs an offset open boundary"), "{err}");
}

#[test]
fn picked_open_3d_edge_run_supports_wear_and_control_compensation() {
    let world = block_world();
    let north = rim_edge(&world, |q| (q[1] - 20.0).abs() < 1e-9);
    for comp in [Compensation::Wear, Compensation::Control] {
        for (lead, ext) in [
            (Lead::Perpendicular { length: R }, 0.0),
            (Lead::Linear { length: R }, 0.0),
            (Lead::Arc { radius: 4.0 }, R),
        ] {
            let (t, warns) = run(
                &world,
                &op(sel("part", north.clone()), comp_contour(10.0, 5.0, lead, ext, comp), AreaControls::default()),
            )
            .expect("picked open 3D edge run with comp");
            assert_eq!(warns, 0, "{comp:?} {lead:?}: {:?}", t.notes);
            assert!(!t.comps.is_empty());
            assert!(t.comps.iter().all(|c| c.is_sane(&t.moves) && c.side == CompSide::Left && c.wear == (comp == Compensation::Wear)));
        }
    }
}

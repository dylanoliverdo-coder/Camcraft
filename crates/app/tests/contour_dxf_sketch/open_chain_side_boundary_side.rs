//! Shared side DTO values cannot change a material-boundary meaning (#4717).
//! Gate map: covers app::project::AreaDto, app::operation (boundary_ctx,
//! generate), app::commands.
//! Provenance: a synthetic box face and the existing material-boundary contract.

use super::*;
use camcraft_app::operation::{AreaControls, OpenBoundary};

#[path = "../area_support/mod.rs"]
mod area_support;

#[test]
fn open_boundary_material_sides_reject_contour_left_right_values() {
    let world = area_support::block_world();
    let top = area_support::top_face(&world, "part", 10.0);
    let north = area_support::rim_edge(&world, |point| (point[1] - 20.0).abs() < 1e-9);
    let base = AreaControls {
        open: Some(OpenBoundary {
            picks: area_support::pick("part", north),
            side: ChainSide::Inside,
        }),
        ..Default::default()
    };
    for side in ["inside", "outside", "left", "right"] {
        let mut stored =
            serde_json::to_value(project::AreaDto::from_controls(&base)).expect("area DTO");
        stored["open"]["side"] = json!(side);
        let dto: project::AreaDto = serde_json::from_value(stored).expect("shared side DTO value");
        let op = area_support::op(
            area_support::sel("part", top.clone()),
            area_support::face(10.0),
            dto.to_controls(),
        );
        let result = operation::generate(&world, &op, "Material boundary");
        if side == "inside" || side == "outside" {
            result.expect("the existing material-boundary values remain supported");
        } else {
            let message = result
                .expect_err("contour direction cannot replace a material-boundary side")
                .to_string();
            let lower = message.to_lowercase();
            assert!(
                lower.contains(side)
                    && lower.contains("boundary")
                    && lower.contains("inside")
                    && lower.contains("outside"),
                "{message}"
            );
        }
    }
}

//! #5617: milling Envelope and Rotary operations take the hidden-rest stock
//! salt so caches saved before #5617 read Stale until regenerated. Turning
//! envelopes and other operation kinds keep their stamps unchanged.
//!
//! Provenance: our own staleness design (see `stamp`), the #3704 / #5609 pattern.

use super::*;

use crate::commands::{AddTool, History, ImportModel};
use crate::geometry::{Point3, cube};
use crate::operation::OpType as T;
use crate::tools::{Tool, catalog};

fn catalog_tool(name: &str) -> Tool {
    catalog()
        .into_iter()
        .find(|(n, _)| *n == name)
        .map(|(_, t)| t)
        .expect("catalog entry")
}

#[test]
fn hidden_rest_stock_salt_covers_milling_envelope_and_rotary_only() {
    const TOOL: &str = "EM-1000-4FL";
    let world = crate::world::new_world();
    let mut h = History::default();
    h.execute(
        &world,
        ImportModel::from_mesh(
            "part",
            cube(Point3::new(-10.0, -10.0, 0.0), Point3::new(10.0, 10.0, 10.0)),
        ),
    );
    h.execute(&world, AddTool::new(&world, TOOL, catalog_tool(TOOL)).expect("tool"));
    let src = SrcRef::Entity("part".into());
    for (ty, expect) in [
        (T::Finish3D, true),
        (T::Contour5D, true),
        (T::Swarf, true),
        (T::Flow5D, true),
        (T::RotaryContour, true),
        (T::RotaryParallel, true),
        (T::RotaryFlow, true),
        (T::Pocket3D, false),
        (T::ProfileFinish, false),
        (T::Facing, false),
    ] {
        let params = crate::operation::seed_params(ty.ordinal());
        let salted = current_stamp(&world, TOOL, &src, &params, "", None).expect("salted");
        SKIP_HIDDEN_REST_SALT.with(|c| c.set(true));
        let unsalted = current_stamp(&world, TOOL, &src, &params, "", None).expect("unsalted");
        SKIP_HIDDEN_REST_SALT.with(|c| c.set(false));
        assert_eq!(salted != unsalted, expect, "{ty:?} salt mismatch");
    }
}

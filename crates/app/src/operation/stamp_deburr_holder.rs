//! The holder-outline term of a Multi-Axis Deburr's stamp (#5637). The
//! Deburr planner swept a tool body as its two enclosing cylinders; it
//! now sweeps the body's own outline, band by band, so the edge segments
//! it cuts or skips change for a tool that carries a spindle-frame body.
//! A path cached before reads Stale once and clears on regenerate. A
//! tool with no body plans exactly as before and keeps its stamp.
//!
//! Provenance: our own staleness model (`stamp.rs`), the scoped-salt
//! pattern of #3452, #5609 and #5681. No vendor material.

use std::hash::Hasher;

use super::*;

#[cfg(test)]
thread_local! {
    /// Test seam: digest as a document saved before #5637 did.
    static SKIP: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

#[cfg(test)]
fn skipped() -> bool {
    SKIP.with(std::cell::Cell::get)
}

#[cfg(not(test))]
const fn skipped() -> bool {
    false
}

/// Write the term for a Multi-Axis Deburr whose tool carries a
/// spindle-frame body; write nothing for each other operation.
pub(super) fn salt(world: &World, tool_name: &str, params: &OpParams, h: &mut impl Hasher) {
    if skipped() || !matches!(params, OpParams::MultiAxisDeburr { .. }) {
        return;
    }
    let body = crate::model::find_by_name(world, tool_name).and_then(|e| crate::tool_body::body_of(world, &e));
    if body.is_some_and(|b| b.profile().is_some()) {
        h.write(b"multiaxis-deburr-holder-outline-5637");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::commands::{AddTool, History, ImportModel, SetStock, SetToolBody};
    use crate::geometry::{cube, Point3};
    use crate::schema::Location;
    use crate::stock::StockShape;
    use crate::tools::catalog;
    use camcraft_tools::spun::SpunPoint;

    /// A block, a box stock and the chamfer mill `CM`, with or without a
    /// drawn holder whose foot is 25 above the tip; the stamp of a
    /// Multi-Axis Deburr (or a 3D Deburr) on it now, and as a document
    /// saved before #5637 carries it.
    fn stamps(holder: bool, multiaxis: bool) -> (u64, u64) {
        let world = crate::world::new_world();
        let mut h = History::default();
        h.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(0.0, 0.0, 0.0), Point3::new(40.0, 40.0, 15.0))));
        h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 40.0, dy: 40.0, dz: 15.0 }, Location::default()).expect("stock"));
        let t = catalog().into_iter().find(|(n, _)| *n == "CM-0600-90").map(|(_, t)| t).expect("catalog");
        h.execute(&world, AddTool::new(&world, "CM", t).expect("tool"));
        if holder {
            let points = vec![SpunPoint::line(25.0, 0.0), SpunPoint::line(25.0, 12.5), SpunPoint::line(80.0, 12.5), SpunPoint::line(80.0, 0.0)];
            h.execute(&world, SetToolBody::spun(&world, "CM", Some(points)).expect("the holder fits"));
        }
        let c = Carried {
            feed: 400.0,
            plunge: 100.0,
            climb: true,
            clearance: Height::fixed(200.0),
            stepover: 1.0,
            stepdown: 1.0,
            top: Height::fixed(15.0),
            bottom: Height::fixed(1.0),
            retract: Height::fixed(50.0),
            tilt: None,
        };
        let kind = if multiaxis { OpType::MultiAxisDeburr } else { OpType::Deburr };
        let params = (kind.info().seed)(&c);
        let src = SrcRef::Entity("part".into());
        let now = current_stamp(&world, "CM", &src, &params, "M1", None).expect("the stamp digests").0;
        SKIP.with(|s| s.set(true));
        let before = current_stamp(&world, "CM", &src, &params, "M1", None).map(|s| s.0);
        SKIP.with(|s| s.set(false));
        (now, before.expect("the old stamp digests"))
    }

    #[test]
    fn a_multiaxis_deburr_with_a_holder_body_saved_before_5637_reads_stale() {
        let (now, before) = stamps(true, true);
        assert_ne!(now, before, "the planner sweeps the body's own outline now: an old cache is stale");
    }

    #[test]
    fn a_tool_with_no_body_and_each_other_kind_keep_their_stamps() {
        let (now, before) = stamps(false, true);
        assert_eq!(now, before, "no body: the plan is the same, no churn");
        let (now, before) = stamps(true, false);
        assert_eq!(now, before, "the 3D Deburr does not sweep the body: no churn");
    }
}

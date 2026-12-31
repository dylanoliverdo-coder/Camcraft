//! The scoped salt of #9200: a V-Carve of a whole model or of the stock is
//! refused by name when a body that it reaches does not tell its outside. A
//! path cached before can be the carve of the land round an engraving whose
//! floor is wound inwards, and the digest of a model does not read the
//! winding. So each V-Carve without picks reads Stale once, and each one with
//! a pick on the stock. A V-Carve of other picks, and every other kind, keeps
//! its stamp.
//! Provenance: our own staleness design (`stamp`, the #3704 law, the #9097
//! pattern); no vendor material.

use std::hash::Hasher;

use flecs_ecs::prelude::World;

use super::{OpParams, SrcRef};

/// Write the #9200 salt into `h` for a V-Carve without picks, or with a pick
/// on the stock.
pub(in crate::operation) fn write(world: &World, setup: Option<&str>, src: &SrcRef, params: &OpParams, h: &mut std::hash::DefaultHasher) {
    let judged = match src {
        SrcRef::Selection(items) => super::vcarve_op::stock::on_stock(world, setup, items),
        SrcRef::Stock | SrcRef::Entity(_) => true,
    };
    if !skip_salt() && judged && matches!(params, OpParams::VCarve { .. }) {
        h.write(b"v-carve-source-winding-9200");
    }
}

#[cfg(test)]
thread_local! {
    /// Test seam: digest as a document saved before the salt did.
    static SKIP_WINDING_SALT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

#[cfg(test)]
fn skip_salt() -> bool {
    SKIP_WINDING_SALT.with(std::cell::Cell::get)
}

#[cfg(not(test))]
const fn skip_salt() -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::{AddTool, History, ImportModel, SetStock};
    use crate::geometry::{Point3, cube};
    use crate::operation::{FeatureSel, GeoSel, OpType, current_stamp, seed_params};
    use crate::schema::Location;
    use crate::stock::StockShape;

    /// Whether the salt changes the stamp of a seeded `kind` on `src`.
    fn changes(kind: OpType, tool: &str, src: &SrcRef) -> bool {
        changes_on(kind, tool, |_| src.clone())
    }

    /// A pick of one face of `entity`.
    fn face_of(world: &World, entity: String) -> SrcRef {
        let e = crate::model::find_by_name(world, &entity).expect("entity");
        let face = crate::model::features_of(world, &e).expect("features").faces.first().expect("a face").id;
        SrcRef::Selection(vec![GeoSel { entity, feature: FeatureSel::Face(face) }])
    }

    /// [`changes`] for a source that is read from the job.
    fn changes_on(kind: OpType, tool: &str, src: impl Fn(&World) -> SrcRef) -> bool {
        let world = crate::world::new_world();
        let mut h = History::default();
        h.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(-5.0, -5.0, 0.0), Point3::new(5.0, 5.0, 10.0))));
        let stock = StockShape::Box { dx: 20.0, dy: 20.0, dz: 10.0 };
        h.execute(&world, SetStock::new(&world, stock, Location::default()).expect("stock"));
        let t = crate::tools::catalog().into_iter().find(|(n, _)| *n == tool).map(|(_, t)| t).expect("catalog");
        h.execute(&world, AddTool::new(&world, tool, t).expect("tool"));
        let src = src(&world);
        let stamp = |before: bool| {
            SKIP_WINDING_SALT.with(|c| c.set(before));
            let s = current_stamp(&world, tool, &src, &seed_params(kind.ordinal()), "Op", None).expect("digest");
            SKIP_WINDING_SALT.with(|c| c.set(false));
            s
        };
        stamp(true) != stamp(false)
    }

    #[test]
    fn a_v_carve_that_reads_a_body_and_was_saved_before_9200_reads_stale_and_no_other() {
        let part = SrcRef::Entity("part".into());
        assert!(changes(OpType::VCarve, "CM-0600-90", &part), "a whole model: stale");
        assert!(changes(OpType::VCarve, "CM-0600-90", &SrcRef::Stock), "the stock: stale");
        assert!(!changes(OpType::VCarve, "CM-0600-90", &SrcRef::Selection(Vec::new())), "no picks yet: kept");
        let on_stock = |world: &World| face_of(world, crate::setup::stock_entity_name(world, None));
        assert!(changes_on(OpType::VCarve, "CM-0600-90", on_stock), "a pick on the stock: stale");
        assert!(!changes_on(OpType::VCarve, "CM-0600-90", |w| face_of(w, "part".into())), "a pick on the part: kept");
        assert!(!changes_on(OpType::Pocket, "EM-0600-4FL", on_stock), "another kind on the stock: kept");
        assert!(!changes(OpType::Pocket, "EM-0600-4FL", &part), "another kind: kept");
    }
}

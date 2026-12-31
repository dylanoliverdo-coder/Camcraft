//! The scoped salt of #8959. A lateral rapid that the program ahead cleared
//! for the cutter is now read for the shank and the holder too, and a 3D
//! Finish hop rides over the stock beside its holder. A cache made before can
//! hold such a rapid with a clean verdict, so it reads Stale once and cannot
//! post. A rapid over the top that the rapid law reads (the higher of the part
//! and the stock) was never in question. So the salt is for an upright op whose
//! clearance plane is under that top, for an upright Drill whose Retract is
//! (its hole-to-hole rapid rides there), and for each upright 3D Finish: its
//! hops ride on the prior stock itself. An op with no known top is salted. A
//! tilted op has no stock of the program ahead to be re-read against. Every
//! other operation keeps its stamp.
//! Provenance: our own staleness design (`stamp`, the #3704 law, the #8825
//! pattern); no vendor material.

use std::hash::Hasher;

use flecs_ecs::prelude::World;

use super::{OpParams, SrcRef};
use crate::geometry::Point3;

/// Whether this op can hold a rapid that #8959 judges again.
fn applies(world: &World, setup: Option<&str>, src: &SrcRef, params: &OpParams) -> bool {
    if params.tilt().is_some() {
        return false;
    }
    if matches!(params, OpParams::Finish3D { .. }) {
        return true;
    }
    let hop = |h: super::ResolvedHeights| match h.retract {
        Some(r) if super::clearance_stock::reread_under_plane(params) => h.clearance.min(r),
        _ => h.clearance,
    };
    let plane = super::resolve_params(world, setup, Some(src), params).ok().map(hop);
    plane.is_some_and(|plane| judged_top(world, setup, src).is_none_or(|top| plane < top))
}

/// The top under which the rapid law reads a lateral rapid (`stock_top_z` in
/// `generate`), or a height over it: the highest of the op's own material, the
/// stock that its setup starts from, and a block that the setup declares beside
/// a carried stock (`carried_stock::judged` encloses the two). A setup that has
/// no stock and takes none is read at the op's own material alone, as the law
/// reads it. `None`: one of them has no known top, or there is none of them.
pub(super) fn judged_top(world: &World, setup: Option<&str>, src: &SrcRef) -> Option<f64> {
    let tops: Vec<f64> = judged_boxes(world, setup, src)?.into_iter().map(|(_, hi)| hi.z).collect();
    tops.iter().all(|z| z.is_finite()).then(|| tops.into_iter().reduce(f64::max)).flatten()
}

/// The boxes that [`judged_top`] reads the top of, as (low, high) corners
/// (#9001 reads them along a tilted tool too).
pub(super) fn judged_boxes(world: &World, setup: Option<&str>, src: &SrcRef) -> Option<Vec<(Point3, Point3)>> {
    use crate::setup_stock::{effective_stock_aabb, has_declared_stock, uses_carried_stock};
    let carried = uses_carried_stock(world, setup);
    let mut boxes = Vec::new();
    if carried || crate::setup::stock_entity(world, setup).is_some() {
        let stock = effective_stock_aabb(world, setup)?;
        boxes.push((stock.min, stock.max));
    }
    if carried && has_declared_stock(world, setup) {
        let declared = crate::model::stock_world_aabb_for(world, setup)?;
        boxes.push((declared.min, declared.max));
    }
    match src {
        SrcRef::Stock => {}
        SrcRef::Entity(name) => boxes.push(entity_box(world, setup, name)?),
        SrcRef::Selection(items) => {
            for item in items {
                boxes.push(entity_box(world, setup, &item.entity)?);
            }
        }
    }
    Some(boxes)
}

/// The box of one source entity, as `material::named_material` reads it; a
/// sketch is its plane's own point.
fn entity_box(world: &World, setup: Option<&str>, name: &str) -> Option<(Point3, Point3)> {
    let entity = crate::model::find_by_name(world, name)?;
    if crate::sketch::is_sketch(world, &entity) {
        return crate::sketch::world_pose(world, &entity).map(|pose| (pose.pos, pose.pos));
    }
    crate::setup_align::entity_aabb_in(world, &entity, setup).map(|b| (b.min, b.max))
}

/// Write the salt into `h` where [`applies`] holds.
pub(in crate::operation) fn write(world: &World, setup: Option<&str>, src: &SrcRef, params: &OpParams, h: &mut std::hash::DefaultHasher) {
    if !skip_salt() && applies(world, setup, src, params) {
        h.write(b"rapid-stack-over-prior-8959");
    }
}

#[cfg(test)]
thread_local! {
    /// Test seam: digest as a document saved before the salt did.
    static SKIP_RAPID_STACK_SALT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

#[cfg(test)]
fn skip_salt() -> bool {
    SKIP_RAPID_STACK_SALT.with(std::cell::Cell::get)
}

#[cfg(not(test))]
const fn skip_salt() -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::{ActivateSetup, AddTool, CreateSetup, History, ImportModel, SetSetupStockSource, SetStock};
    use crate::geometry::cube;
    use crate::operation::{Height, OpType, Tilt, current_stamp, seed_params};
    use crate::schema::Location;
    use crate::setup_stock::StockSource;
    use crate::stock::StockShape;

    /// Whether the salt moves the stamp of an op on `src` in `setup`.
    fn salted_on(world: &World, setup: Option<&str>, src: &SrcRef, p: &OpParams) -> bool {
        let stamp = |before: bool| {
            SKIP_RAPID_STACK_SALT.with(|c| c.set(before));
            let s = current_stamp(world, "EM8", src, p, "Op", setup).expect("digest");
            SKIP_RAPID_STACK_SALT.with(|c| c.set(false));
            s
        };
        stamp(true) != stamp(false)
    }

    fn add_mill(world: &World, h: &mut History) {
        let mill = crate::tools::catalog().into_iter().find(|(n, _)| *n == "EM-0800-4FL").map(|(_, t)| t).expect("end mill");
        h.execute(world, AddTool::new(world, "EM8", mill).expect("tool"));
    }

    fn set_block(world: &World, h: &mut History, dz: f64) {
        let stock = StockShape::Box { dx: 80.0, dy: 50.0, dz };
        h.execute(world, SetStock::new(world, stock, Location::default()).expect("stock"));
    }

    fn drill(clearance: f64, hop: Option<f64>) -> OpParams {
        let mut p = seed_params(OpType::Drill.ordinal());
        if let OpParams::Drill { clearance_z, retract_z, top_z, .. } = &mut p {
            (*clearance_z, *retract_z, *top_z) = (Height::fixed(clearance), hop.map(Height::fixed), Height::fixed(5.0));
        }
        p
    }

    #[test]
    fn only_an_op_whose_rapids_are_read_again_reads_stale() {
        let world = crate::world::new_world();
        let mut h = History::default();
        set_block(&world, &mut h, 10.0);
        add_mill(&world, &mut h);
        let salted = |p: &OpParams| salted_on(&world, None, &SrcRef::Stock, p);
        let face = |clearance: f64, lean: Option<Tilt>| {
            let mut p = seed_params(OpType::Face.ordinal());
            if let OpParams::Face { cut_z, clearance_z, tilt, .. } = &mut p {
                (*cut_z, *clearance_z, *tilt) = (Height::fixed(5.0), Height::fixed(clearance), lean);
            }
            p
        };
        assert!(salted(&drill(30.0, Some(8.0))), "a drill that hops in the stock: stale");
        assert!(!salted(&drill(30.0, Some(10.0))), "a drill that hops at the stock top: kept");
        assert!(!salted(&drill(30.0, None)), "a drill that hops at Clearance: kept");
        assert!(salted(&seed_params(OpType::Finish3D.ordinal())), "a 3D Finish: stale");
        assert!(salted(&face(8.0, None)), "a clearance plane in the stock: stale");
        assert!(!salted(&face(10.0, None)), "a clearance plane at the stock top: kept");
        assert!(!salted(&face(30.0, None)), "a clearance plane over the stock: kept");
        let lean = Tilt { basis_version: 1, a_deg: 45.0, b_deg: 0.0, origin: [0.0, 0.0, 5.0] };
        assert!(!salted(&face(8.0, Some(lean))), "tilted: kept");
    }

    /// The rapid law reads up to the higher of the part and the stock, so a
    /// plane between the two tops is judged again.
    #[test]
    fn a_plane_under_a_part_taller_than_its_stock_reads_stale() {
        let world = crate::world::new_world();
        let mut h = History::default();
        add_mill(&world, &mut h);
        h.execute(&world, ImportModel::from_mesh("boss", cube(Point3::new(-5.0, -5.0, 0.0), Point3::new(5.0, 5.0, 20.0))));
        let boss = SrcRef::Entity("boss".into());
        assert!(salted_on(&world, None, &boss, &drill(30.0, Some(12.0))), "no stock, under the part: stale");
        assert!(!salted_on(&world, None, &boss, &drill(30.0, Some(25.0))), "no stock, over the part: kept");
        set_block(&world, &mut h, 10.0);
        assert!(salted_on(&world, None, &boss, &drill(30.0, Some(12.0))), "over the stock, under the part: stale");
        assert!(!salted_on(&world, None, &boss, &drill(30.0, Some(20.0))), "at the part top: kept");
        assert!(!salted_on(&world, None, &SrcRef::Stock, &drill(30.0, Some(12.0))), "the stock is the source: kept");
    }

    /// A setup that takes the stock of an earlier one and declares a taller
    /// block is judged against the box around the two.
    #[test]
    fn a_plane_under_a_block_declared_over_the_carried_stock_reads_stale() {
        let world = crate::world::new_world();
        let mut h = History::default();
        add_mill(&world, &mut h);
        h.execute(&world, CreateSetup::new(&world, Some("Setup1"), None).expect("Setup1"));
        set_block(&world, &mut h, 10.0);
        h.execute(&world, CreateSetup::new(&world, Some("Setup2"), Some("Setup1")).expect("Setup2"));
        h.execute(&world, SetSetupStockSource::new(&world, "Setup2", StockSource::FromPrevious).expect("carry"));
        let salted = |hop: f64| salted_on(&world, Some("Setup2"), &SrcRef::Stock, &drill(50.0, Some(hop)));
        assert!(salted(8.0) && !salted(12.0), "the carried stock alone: its own top");
        h.execute(&world, ActivateSetup::new(&world, Some("Setup2")).expect("activate"));
        set_block(&world, &mut h, 30.0);
        assert!(salted(12.0), "under the declared block: stale");
        assert!(!salted(30.0), "at the top of the declared block: kept");
    }
}

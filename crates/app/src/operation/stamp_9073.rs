//! The scoped salt of #9073. A setup that takes the stock of an earlier one
//! and declares a taller block is now read against that block: the program
//! ahead starts at the declared top. A cache made before can hold a feed whose
//! holder goes through the declared material with a clean verdict, so each
//! operation of such a setup reads Stale once and cannot post. The declared
//! block is digested with it: the term of an operation on the Stock holds the
//! carried stock only, so a change of that block left it fresh. A declared
//! block at or under the carried top changes no stamp, where the carried stock
//! fills its bounds.
//!
//! #9139: a carried stock that can leave a part of its bounds empty (a round, a
//! model, a turned box) has its own salt, with the stock that the setup
//! declares and the one that it takes. The stamp cuts no grid to see if there
//! is a gap, so a path of such a setup can read Stale once with an equal result.
//!
//! #9199: the same salt answers for a declared block that goes under the carried
//! stock, also under a box that fills its bounds. Its word is a new one: a path
//! made with the word of #9139 was not judged on the material under that stock.
//!
//! #9293: a declared model has a word of its own. A model that is not surely closed is
//! read as its solid outer box now, and a closed one body by body. A path of the word of
//! #9199 was judged on a reading that could take declared material for air. A declared
//! box or bar is read as before and keeps that word. A path at more than one place of a
//! pattern folder (#9212) reads such a model in the other cases too, so there it has a
//! word also.
//! Provenance: our own staleness design (`stamp`, the #3704 law, the #8825
//! pattern); no vendor material.

use crate::rest::DeclaredReach;
use crate::stock::StockShape;
use flecs_ecs::prelude::World;
use std::hash::Hasher;

/// Write the salt and the declared block into `h` where the setup of
/// `op_name` declares a block over the carried stock.
pub(in crate::operation) fn write(world: &World, op_name: &str, setup: Option<&str>, h: &mut std::hash::DefaultHasher) {
    let reach = crate::rest::declared_reach(world, op_name, setup);
    match reach {
        Some(DeclaredReach::Over) => {
            h.write(b"declared-over-carried-9073");
            if let Some(b) = crate::model::stock_world_aabb_for(world, setup) {
                for v in [b.min.x, b.min.y, b.min.z, b.max.x, b.max.y, b.max.z] {
                    h.write_u64(v.to_bits());
                }
            }
        }
        Some(DeclaredReach::Gaps) => {
            let model = declares_a_model(world, setup) && !old_word();
            h.write(if model { b"declared-gaps-9293" } else { b"declared-gaps-9199" });
            if crate::operation::write_setup_stock(world, setup, h).is_none() {
                h.write_u8(0xfe);
            }
        }
        None => {}
    }
    let carried = crate::setup_stock::uses_carried_stock(world, setup) && crate::setup_stock::has_declared_stock(world, setup);
    if reach != Some(DeclaredReach::Gaps) && carried && declares_a_model(world, setup) && !old_word() && crate::rest::places(world, op_name) != [[0.0; 3]] {
        h.write(b"declared-copies-9293");
        if crate::operation::write_setup_stock(world, setup, h).is_none() {
            h.write_u8(0xfe);
        }
    }
}

/// Is the stock that `setup` declares read from a model?
fn declares_a_model(world: &World, setup: Option<&str>) -> bool {
    let shape = crate::setup::stock_entity(world, setup).and_then(|e| crate::model::stock_def_of(world, &e));
    matches!(shape, Some(StockShape::FromModel { .. }))
}

#[cfg(test)]
thread_local! {
    /// Test seam: the digest of a document saved before #9293.
    static OLD_WORD: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

#[cfg(test)]
fn old_word() -> bool {
    OLD_WORD.with(std::cell::Cell::get)
}

#[cfg(not(test))]
const fn old_word() -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::{ActivateSetup, AddTool, CreateOperation, CreateSetup, GenerateOperation, History, ImportModel, SetSetupStockSource, SetStock};
    use crate::geometry::{Mesh, Point3, Triangle, cube};
    use crate::operation::{Height, OpParams, OpStatus, OpType, SrcRef, current_stamp, seed_params, status_of};
    use crate::schema::Location;
    use crate::setup_stock::StockSource;
    use crate::tools::catalog;

    fn block(x0: f64, x1: f64) -> Vec<Triangle> {
        cube(Point3::new(x0, -20.0, -20.0), Point3::new(x1, 20.0, 30.0)).facets.to_vec()
    }

    /// Setup1 with a box of 30 mm. Setup2 takes it, declares `declared` that goes
    /// 20 mm under it, and has the generated operation `Disc` beside it.
    fn world(declared: Option<Vec<Triangle>>) -> (World, History) {
        let w = crate::world::new_world();
        let mut h = History::default();
        h.execute(&w, CreateSetup::new(&w, Some("Setup1"), None).expect("Setup1"));
        h.execute(&w, SetStock::new(&w, StockShape::Box { dx: 100.0, dy: 40.0, dz: 30.0 }, Location::default()).expect("stock"));
        h.execute(&w, CreateSetup::new(&w, Some("Setup2"), Some("Setup1")).expect("Setup2"));
        h.execute(&w, SetSetupStockSource::new(&w, "Setup2", StockSource::FromPrevious).expect("carry"));
        h.execute(&w, ActivateSetup::new(&w, Some("Setup2")).expect("activate"));
        let (shape, at) = match declared {
            Some(facets) => {
                h.execute(&w, ImportModel::from_mesh("blank", Mesh::from_facets(facets)));
                (StockShape::FromModel { source: "blank".into() }, Location::default())
            }
            None => (StockShape::Box { dx: 100.0, dy: 40.0, dz: 50.0 }, Location { pos: Point3::new(0.0, 0.0, -20.0), ..Default::default() }),
        };
        h.execute(&w, SetStock::new(&w, shape, at).expect("declared"));
        let mill = catalog().into_iter().find(|(n, _)| *n == "EM-0600-4FL").map(|(_, t)| t).expect("catalog");
        h.execute(&w, AddTool::new(&w, "Mill", mill).expect("tool"));
        let mut disc = seed_params(OpType::Circular.ordinal());
        if let OpParams::Circular { center, radius, clearance_z, retract_z, top_z, bottom_z, .. } = &mut disc {
            (*center, *radius) = (crate::geo2d::Point2::new(0.0, 45.0), 6.0);
            (*clearance_z, *retract_z) = (Height::fixed(55.0), Some(Height::fixed(12.0)));
            (*top_z, *bottom_z) = (Height::fixed(11.0), Height::fixed(8.0));
        }
        h.execute(&w, CreateOperation::new(&w, "Disc", "Mill", SrcRef::Stock, disc).expect("create"));
        h.execute(&w, GenerateOperation::new(&w, "Disc").expect("generate"));
        (w, h)
    }

    /// The stamp of `Disc` now, and as a build before #9293 wrote it.
    fn stamps(world: &World) -> (u64, u64) {
        let e = crate::model::find_by_name(world, "Disc").expect("Disc");
        let op = crate::model::operation_of(world, &e).expect("operation");
        let read = || current_stamp(world, &op.tool, &op.src, &op.params, "Disc", op.setup.as_deref()).expect("stamp").0;
        let now = read();
        OLD_WORD.with(|c| c.set(true));
        let before = read();
        OLD_WORD.with(|c| c.set(false));
        (now, before)
    }

    #[test]
    fn a_declared_box_keeps_its_stamp() {
        let (world, _) = world(None);
        assert_eq!(crate::rest::declared_reach(&world, "Disc", Some("Setup2")), Some(DeclaredReach::Gaps));
        let (now, before) = stamps(&world);
        assert_eq!(now, before);
    }

    /// A declared model that is as deep as the carried box and wider: a path at one place
    /// is read as before, and a path of a pattern folder has a word.
    #[test]
    fn a_path_of_a_folder_beside_a_wider_declared_model_reads_stale() {
        let wide = cube(Point3::new(-60.0, -20.0, 0.0), Point3::new(60.0, 20.0, 30.0)).facets.to_vec();
        let (world, mut h) = world(Some(wide));
        assert_eq!(crate::rest::declared_reach(&world, "Disc", Some("Setup2")), None);
        let (now, before) = stamps(&world);
        assert_eq!(now, before, "in no folder");
        let kind = crate::schema::PatternKind::Linear { dir: [1.0, 0.0, 0.0], count: 2, spacing: 50.0 };
        h.execute(&world, crate::commands::CreatePatternFolder::new(&world, &kind, Default::default(), &["Disc".to_owned()]).expect("folder"));
        let (now, before) = stamps(&world);
        assert_ne!(now, before, "in a folder");
    }

    /// A path stored over a declared model with several shells, or with an open one, was
    /// judged by a different reading of that model. It is out of date after a load.
    #[test]
    fn a_path_over_a_declared_model_saved_before_9293_reads_stale_and_does_not_post() {
        let mut open = block(-50.0, 50.0);
        open.remove(0);
        let several = [block(-50.0, -10.0), block(10.0, 50.0)].concat();
        let several_open = [open.clone(), block(-5.0, 5.0)].concat();
        for (what, facets) in [("several shells", several), ("an open shell", open), ("several, one open", several_open)] {
            let (world, _) = world(Some(facets));
            let (now, before) = stamps(&world);
            assert_ne!(now, before, "{what}");
            let path = std::env::temp_dir().join(format!("camcraft-9293-{}.camproj", std::process::id()));
            crate::project::save(&world, &path).expect("save");
            let text = std::fs::read_to_string(&path).expect("read");
            let stamp = format!("\"stamp\": {now}");
            assert_eq!(text.matches(&stamp).count(), 1, "{what}: the file holds the stamp one time");
            let load = |text: &str| {
                std::fs::write(&path, text).expect("write");
                let back = crate::world::new_world();
                crate::project::load(&back, &path).expect("load");
                let e = crate::model::find_by_name(&back, "Disc").expect("Disc");
                (status_of(&back, &e), back)
            };
            assert_ne!(load(&text).0, OpStatus::Stale, "{what}: a path of this build is current");
            let (old, back) = load(&text.replace(&stamp, &format!("\"stamp\": {before}")));
            let _ = std::fs::remove_file(&path);
            assert_eq!(old, OpStatus::Stale, "{what}");
            let err = crate::posting::post_setup_unwritten(&back).map(|_| ()).expect_err("a stale path does not post");
            assert!(err.contains("Disc: inputs moved since generation"), "{what}: {err}");
            let mut h = History::default();
            h.execute(&back, GenerateOperation::new(&back, "Disc").expect("generate"));
            let e = crate::model::find_by_name(&back, "Disc").expect("Disc");
            assert_ne!(status_of(&back, &e), OpStatus::Stale, "{what}: stale one time only");
        }
    }
}

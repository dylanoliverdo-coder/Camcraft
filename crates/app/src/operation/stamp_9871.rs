//! The scoped salt of #9871. Two finished parts at two copies of a pattern folder were one plate when they shared more than noise, also
//! where only the rounding of the pitch made them share it: at 1.5748 in for a part of 40 mm the next part was not read, and a slot into
//! it posted. A path that was made before can stand in such a folder, so it reads Stale once. The question is the one of the law itself
//! ([`super::copy_parts::a_step_decides`]), so at each other pitch, and in no folder, an operation keeps its stamp.
//! Provenance: our own staleness design (`stamp`, the #3704 law, the #9402 pattern); no vendor material.

use std::hash::Hasher;

use flecs_ecs::prelude::World;

use super::SrcRef;

/// Write the salt into `h` where the rounding of the pitch decides about two finished parts.
pub(in crate::operation) fn write(world: &World, op_name: &str, setup: Option<&str>, src: &SrcRef, h: &mut std::hash::DefaultHasher) {
    if !skip_salt() && super::copy_parts::a_step_decides(world, op_name, setup, src) {
        h.write(b"a-rounded-pitch-between-two-parts-9871");
    }
}

#[cfg(test)]
thread_local! {
    /// Test seam: digest as a document saved before the salt did.
    static SKIP_PART_STEP_SALT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

#[cfg(test)]
fn skip_salt() -> bool {
    SKIP_PART_STEP_SALT.with(std::cell::Cell::get)
}

#[cfg(not(test))]
const fn skip_salt() -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::{AddTool, CreateOperation, CreatePatternFolder, GenerateOperation, History, ImportModel, SetStock};
    use crate::geometry::{Point3, cube};
    use crate::operation::{Height, OpParams, OpStatus, OpType, seed_params, status_of};
    use crate::schema::{Location, PatternKind};
    use crate::stock::StockShape;

    /// The status of a Face that was generated before the salt, in a folder of `kind` with the copies `off`. The part is 40 mm wide, and
    /// the stock is far wider, so no other word of #9402 is in question.
    fn status(kind: &PatternKind, off: &[u32], suppressed: bool) -> OpStatus {
        status_of_a(20.0, kind, off, suppressed)
    }

    /// The same for a part that goes from -`y` to `y`.
    fn status_of_a(y: f64, kind: &PatternKind, off: &[u32], suppressed: bool) -> OpStatus {
        let world = crate::world::new_world();
        let mut h = History::default();
        let mill = crate::tools::catalog().into_iter().find(|(n, _)| *n == "EM-0800-4FL").map(|(_, t)| t).expect("end mill");
        h.execute(&world, AddTool::new(&world, "EM8", mill).expect("tool"));
        h.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(-20.0, -y, 0.0), Point3::new(20.0, y, 10.0))));
        h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 400.0, dy: 2.0 * y + 20.0, dz: 12.0 }, Location::default()).expect("stock"));
        let mut p = seed_params(OpType::Face.ordinal());
        let OpParams::Face { cut_z, clearance_z, .. } = &mut p else { panic!("a face") };
        (*cut_z, *clearance_z) = (Height::fixed(11.0), Height::fixed(40.0));
        h.execute(&world, CreateOperation::new(&world, "Op", "EM8", SrcRef::Stock, p).expect("operation"));
        h.execute(&world, CreatePatternFolder::new(&world, kind, Default::default(), &["Op".to_owned()]).expect("folder"));
        let (key, mut def) = crate::pattern_folder::folder_of_member(&world, "Op").expect("a folder");
        (def.disabled_instances, def.suppressed) = (off.to_vec(), suppressed);
        crate::model::find_by_name(&world, &key).expect("the folder").entity_view(&world).set(def);
        SKIP_PART_STEP_SALT.with(|c| c.set(true));
        h.execute(&world, GenerateOperation::new(&world, "Op").expect("path"));
        let op = crate::model::find_by_name(&world, "Op").expect("op");
        let before = status_of(&world, &op);
        SKIP_PART_STEP_SALT.with(|c| c.set(false));
        assert_eq!(before, OpStatus::Ok, "before the salt");
        status_of(&world, &op)
    }

    fn row(count: u32, spacing: f64) -> PatternKind {
        PatternKind::Linear { dir: [1.0, 0.0, 0.0], count, spacing }
    }

    #[test]
    fn an_old_path_reads_stale_only_where_the_rounding_decides() {
        for (pitch, stale) in [
            (1.5748 * 25.4, true),
            (1.574_803 * 25.4, true),
            (40.0 - 0.0127, true),
            (40.0 - 0.0128, false),
            (39.9, false),
            (40.0, false),
            (40.001, false),
            (50.0, false),
        ] {
            let want = if stale { OpStatus::Stale } else { OpStatus::Ok };
            assert_eq!(status(&row(2, pitch), &[], false), want, "{pitch}");
        }
        assert_eq!(status(&row(3, 0.787 * 25.4), &[], false), OpStatus::Stale, "two pitches");
        assert_eq!(status(&row(2, 0.787 * 25.4), &[], false), OpStatus::Ok, "one of them");
        let grid = PatternKind::Grid { dir1: [1.0, 0.0, 0.0], count1: 2, spacing1: 60.0, dir2: [0.0, 1.0, 0.0], count2: 2, spacing2: 1.5748 * 25.4 };
        assert_eq!(status(&grid, &[], false), OpStatus::Stale, "along Y of a grid");
    }

    /// The two directions of a grid that leans cancel each other along X. The rounding of each step decides there, and not one factor.
    #[test]
    fn a_grid_that_leans_reads_stale_where_its_steps_decide() {
        let grid = |spacing1, spacing2| PatternKind::Grid { dir1: [1.0, 0.0, 0.0], count1: 2, spacing1, dir2: [0.5, 0.75_f64.sqrt(), 0.0], count2: 2, spacing2 };
        for (s1, s2, want) in [
            (7.874 * 25.4, 12.599 * 25.4, OpStatus::Stale),
            (200.001, 320.002, OpStatus::Ok),
            (199.9, 320.0, OpStatus::Ok),
        ] {
            assert_eq!(status_of_a(150.0, &grid(s1, s2), &[], false), want, "{s1}, {s2}");
        }
    }

    /// With copy 1 off no part of it is there, so the drawn one keeps its law. The other copies are read as before.
    #[test]
    fn a_copy_that_is_off_moves_no_stamp() {
        let pitch = 1.5748 * 25.4;
        assert_eq!(status(&row(2, pitch), &[1], false), OpStatus::Ok, "copy 2 alone");
        assert_eq!(status(&row(2, pitch), &[2], false), OpStatus::Ok, "copy 1 alone");
        assert_eq!(status(&row(3, pitch), &[1], false), OpStatus::Stale, "copies 2 and 3");
        assert_eq!(status(&row(2, pitch), &[], true), OpStatus::Ok, "a suppressed folder");
    }
}

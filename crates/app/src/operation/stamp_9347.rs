//! The scoped salt of #9347: a feed straight down of a tool that does not cut at its centre is read at each copy of a pattern folder,
//! and beside a block that only another folder shows (#9280).
//! A cache from before can hold such a feed into solid at a copy with a clean verdict, so it reads Stale one time and cannot post.
//! Provenance: our own staleness design (`stamp`, the #3704 law); no vendor material.

use std::hash::Hasher;

use flecs_ecs::prelude::World;

use super::OpParams;

/// Write the salt into `h` where the operation has copies or another folder shows a block (`beside`), and where [`super::plunge_copies`] reads the operation.
pub(in crate::operation) fn write(world: &World, tool_name: &str, params: &OpParams, beside: bool, h: &mut std::hash::DefaultHasher) {
    if beside && !skip_salt() && super::plunge_copies::reads_named(world, tool_name, params) {
        h.write(b"plunge-at-each-copy-9347");
    }
}

#[cfg(test)]
thread_local! {
    /// Test seam: the digest of a document saved before the salt.
    static SKIP_SALT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

#[cfg(test)]
fn skip_salt() -> bool {
    SKIP_SALT.with(std::cell::Cell::get)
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
    use crate::operation::{Height, OpStatus, OpType, SrcRef, current_stamp, seed_params, status_of};
    use crate::schema::PatternKind;
    use crate::stock::StockShape;
    use crate::tools::{Tool, catalog};

    #[derive(Clone, Copy, Debug, PartialEq)]
    enum Folder {
        /// "Op" is in no folder, and no other folder is there.
        None,
        /// "Op" is in a folder of 2 copies. Copy 2 is off the block too.
        Own,
        /// "Op" is in no folder. "Other" after it has a copy 200 mm away, on a block of its own that "Op" does not meet (#9280).
        Other,
    }

    /// A block, a coupon in front of it, and the operation "Op" of `kind` on the coupon. Its path has no finding.
    fn world(kind: OpType, center_cutting: bool, folder: Folder) -> (World, History) {
        let w = crate::world::new_world();
        let mut h = History::default();
        h.execute(&w, ImportModel::from_mesh("coupon", cube(Point3::new(-10.0, 75.0, 24.0), Point3::new(10.0, 85.0, 30.0))));
        h.execute(&w, SetStock::new(&w, StockShape::Box { dx: 100.0, dy: 40.0, dz: 30.0 }, Default::default()).expect("stock"));
        let mill = catalog().into_iter().find(|(n, _)| *n == "EM-0600-4FL").map(|(_, t)| t).expect("catalog");
        h.execute(&w, AddTool::new(&w, "Mill", Tool { center_cutting, ..mill }).expect("tool"));
        let mut p = seed_params(kind.ordinal());
        if let OpParams::Contour { top_z, bottom_z, retract_z, clearance_z, .. } = &mut p {
            (*top_z, *bottom_z) = (Height::fixed(30.0), Height::fixed(27.0));
            (*retract_z, *clearance_z) = (Height::fixed(40.0), Height::fixed(55.0));
        }
        h.execute(&w, CreateOperation::new(&w, "Op", "Mill", SrcRef::Entity("coupon".into()), p.clone()).expect("create"));
        let (member, dir, spacing) = match folder {
            Folder::None => return (w, h),
            // 10 mm of room between the 10 mm wide parts: the 6 mm mill goes round each copy and cuts no other one (#9434).
            Folder::Own => ("Op", -1.0, 20.0),
            Folder::Other => ("Other", 1.0, 200.0),
        };
        if folder == Folder::Other {
            if let OpParams::Contour { bottom_z, .. } = &mut p {
                *bottom_z = Height::fixed(28.0);
            }
            h.execute(&w, CreateOperation::new(&w, member, "Mill", SrcRef::Entity("coupon".into()), p).expect("create"));
        }
        let row = PatternKind::Linear { dir: [0.0, dir, 0.0], count: 2, spacing };
        h.execute(&w, CreatePatternFolder::new(&w, &row, Default::default(), &[member.to_owned()]).expect("folder"));
        (w, h)
    }

    /// The stamp of "Op" now, and as a build before the salt wrote it.
    fn stamps(w: &World) -> (u64, u64) {
        let e = crate::model::find_by_name(w, "Op").expect("Op");
        let op = crate::model::operation_of(w, &e).expect("operation");
        let read = || current_stamp(w, &op.tool, &op.src, &op.params, "Op", op.setup.as_deref()).expect("stamp").0;
        let now = read();
        SKIP_SALT.with(|c| c.set(true));
        let before = read();
        SKIP_SALT.with(|c| c.set(false));
        (now, before)
    }

    #[test]
    fn only_a_mill_that_does_not_cut_at_its_centre_moves_its_stamp_beside_a_folder() {
        for (kind, center_cutting, folder, moves) in [
            (OpType::Contour, false, Folder::Own, true),
            (OpType::Face, false, Folder::Own, true),
            (OpType::Pocket, false, Folder::Own, true),
            (OpType::Contour, false, Folder::Other, true),
            (OpType::Face, false, Folder::Other, true),
            (OpType::Contour, true, Folder::Own, false),
            (OpType::Contour, true, Folder::Other, false),
            (OpType::Contour, false, Folder::None, false),
            (OpType::Trace, false, Folder::Own, false),
            (OpType::Trace, false, Folder::Other, false),
        ] {
            let (now, before) = stamps(&world(kind, center_cutting, folder).0);
            assert_eq!(now != before, moves, "{kind:?}, cuts at its centre {center_cutting}, folder {folder:?}");
        }
    }

    #[test]
    fn a_cache_saved_before_the_fix_reads_stale_one_time_and_does_not_post() {
        for folder in [Folder::Own, Folder::Other] {
            reads_stale_one_time(folder);
        }
    }

    fn reads_stale_one_time(folder: Folder) {
        let (w, mut h) = world(OpType::Contour, false, folder);
        h.execute(&w, GenerateOperation::new(&w, "Op").expect("generate"));
        if folder == Folder::Other {
            h.execute(&w, GenerateOperation::new(&w, "Other").expect("generate"));
        }
        let (now, before) = stamps(&w);
        let path = std::env::temp_dir().join(format!("camcraft-9347-{folder:?}-{}.camproj", std::process::id()));
        crate::project::save(&w, &path).expect("save");
        let text = std::fs::read_to_string(&path).expect("read");
        let stamp = format!("\"stamp\": {now}");
        assert_eq!(text.matches(&stamp).count(), 1, "the file holds the stamp one time");
        let load = |text: &str| {
            std::fs::write(&path, text).expect("write");
            let back = crate::world::new_world();
            crate::project::load(&back, &path).expect("load");
            back
        };
        let status = |w: &World| status_of(w, &crate::model::find_by_name(w, "Op").expect("Op"));
        assert_eq!(status(&load(&text)), OpStatus::Ok, "a cache of this build is current");
        let old = load(&text.replace(&stamp, &format!("\"stamp\": {before}")));
        let _ = std::fs::remove_file(&path);
        assert_eq!(status(&old), OpStatus::Stale);
        let err = crate::posting::post_setup_unwritten(&old).map(|_| ()).expect_err("a stale path does not post");
        assert!(err.contains("Op: inputs moved since generation"), "{err}");
        History::default().execute(&old, GenerateOperation::new(&old, "Op").expect("generate"));
        assert_eq!(status(&old), OpStatus::Ok, "one time");
        let posted = crate::posting::post_setup_unwritten(&old).map(|_| ());
        assert_eq!(posted, Ok(()), "{folder:?} posts after one generate");
    }
}

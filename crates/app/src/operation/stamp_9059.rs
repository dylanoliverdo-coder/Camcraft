//! The scoped salt of #9059. The rapid law of #9001 did not read a boring bar
//! with a nose radius on a mill. Now it does, so a path saved before can hold a
//! rapid with a clean verdict: it reads Stale once and cannot post. The salt is
//! for a mill's hole cycle with such a bar, where [`super::stamp_9001`] says
//! that a rapid is judged: at its own place, at a copy of a pattern folder, or
//! beside a block of another folder. A fine bore is always judged, for its step
//! off the wall is a rapid at the bottom of its hole. Each other tool and a
//! turned bore keep their stamp.
//! Provenance: our own staleness design (`stamp`, the #3704 law, the #9001
//! pattern); no vendor material.

use std::hash::Hasher;

use flecs_ecs::prelude::World;

use super::OpParams;

/// Whether this is a mill's hole cycle with a bar that has a nose radius.
fn bar_with_a_nose(world: &World, tool_name: &str, params: &OpParams) -> bool {
    // No tool, no path: the digest names that itself.
    matches!(params, OpParams::Drill { .. })
        && crate::model::find_by_name(world, tool_name).and_then(|e| crate::model::tool_of(world, &e)).is_some_and(|tool| {
            let nose = tool.geom().nose_radius;
            nose.is_finite() && nose > 0.0
        })
}

/// Write the salt into `h` for such a bar where a rapid is `judged`.
pub(in crate::operation) fn write(world: &World, tool_name: &str, params: &OpParams, judged: bool, h: &mut std::hash::DefaultHasher) {
    if judged && !skip_salt() && bar_with_a_nose(world, tool_name, params) {
        h.write(b"rapid-stack-boring-bar-nose-9059");
    }
}

#[cfg(test)]
thread_local! {
    /// Test seam: digest as a document saved before the salt did.
    static SKIP_BAR_SALT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

#[cfg(test)]
fn skip_salt() -> bool {
    SKIP_BAR_SALT.with(std::cell::Cell::get)
}

#[cfg(not(test))]
const fn skip_salt() -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::{AddTool, CreateOperation, CreatePatternFolder, GenerateOperation, History, ImportModel, SetStock};
    use crate::drilling::{CycleChoice, Hole};
    use crate::geo2d::Point2;
    use crate::geometry::{Point3, cube};
    use crate::operation::{Height, OpStatus, OpType, SrcRef, current_stamp, seed_params, status_of};
    use crate::schema::{Location, PatternKind};
    use crate::stock::StockShape;
    use crate::tools::Tool;

    /// `tool` over a 30 mm block.
    fn world(tool: &Tool) -> (World, History) {
        let world = crate::world::new_world();
        let mut h = History::default();
        h.execute(&world, AddTool::new(&world, "T", tool.clone()).expect("tool"));
        h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 80.0, dy: 50.0, dz: 30.0 }, Location::default()).expect("stock"));
        (world, h)
    }

    /// A hole cycle with a hop at `hop`.
    fn holes(cycle: CycleChoice, hop: f64) -> OpParams {
        let mut p = seed_params(OpType::Drill.ordinal());
        if let OpParams::Drill { clearance_z, retract_z, top_z, cycle: c, .. } = &mut p {
            (*clearance_z, *retract_z, *top_z, *c) = (Height::fixed(50.0), Some(Height::fixed(hop)), Height::fixed(5.0), cycle);
        }
        p
    }

    /// The stamp now, and as a build before the salt wrote it.
    fn stamps(world: &World, src: &SrcRef, p: &OpParams) -> (u64, u64) {
        let read = || current_stamp(world, "T", src, p, "Op", None).expect("digest").0;
        let now = read();
        SKIP_BAR_SALT.with(|c| c.set(true));
        let before = read();
        SKIP_BAR_SALT.with(|c| c.set(false));
        (now, before)
    }

    /// Whether the salt moves the stamp of a hole cycle on the stock.
    fn salted(tool: &Tool, cycle: CycleChoice, hop: f64) -> bool {
        let (now, before) = stamps(&world(tool).0, &SrcRef::Stock, &holes(cycle, hop));
        now != before
    }

    /// The catalog's 10 mm bar with 19 mm of flute, a 12 mm shank and a 20 mm holder.
    fn bar() -> Tool {
        let bar = crate::tools::catalog().into_iter().find(|(n, _)| *n == "BR-1000").map(|(_, t)| t).expect("bar");
        Tool { flute_len: 19.0, shank_d: 12.0, holder_d: 20.0, holder_len: 25.0, ..bar }
    }

    #[test]
    fn only_a_bar_with_a_nose_whose_stack_can_ride_under_the_stock_top_reads_stale() {
        let bore = CycleChoice::Bore;
        assert!(bar().nose_radius > 0.0, "the catalog's bar has a nose");
        assert!(salted(&bar(), bore, 10.0), "the shank starts at Z29: stale");
        assert!(!salted(&bar(), bore, 11.0), "the shank starts at the top: kept");
        let thin = |shank_len: f64| Tool { shank_d: 10.0, shank_len, ..bar() };
        assert!(salted(&thin(0.5), bore, 10.0), "a shank as thin as the bar, the holder starts at Z29.5: stale");
        assert!(!salted(&thin(1.0), bore, 10.0), "a shank as thin as the bar, the holder starts at the top: kept");
        assert!(!salted(&Tool { nose_radius: 0.0, ..bar() }, bore, 10.0), "no nose, #9001 read it: kept");
        let drill = crate::tools::catalog().into_iter().find(|(n, _)| *n == "DR-0600").map(|(_, t)| t).expect("drill");
        assert!(!salted(&Tool { nose_radius: 0.4, holder_d: 20.0, holder_len: 25.0, ..drill }, CycleChoice::Drill, 1.0), "a drill has no nose: kept");
    }

    /// The step off the wall is a rapid at the bottom of the hole.
    #[test]
    fn a_fine_bore_reads_stale_whatever_its_retract() {
        let fine = CycleChoice::fine_bore(0.0, -0.3).expect("a shift");
        assert!(salted(&bar(), fine, 40.0));
        assert!(!salted(&Tool { nose_radius: 0.0, ..bar() }, fine, 40.0), "no nose: not of this salt");
    }

    /// A vouch or a fresh import clears the mark of a model of unknown fidelity and moves no input of the path, so it moves no stamp.
    #[test]
    fn a_cleared_mark_of_unknown_fidelity_moves_no_stamp_of_a_bar() {
        let (w, mut h) = world(&bar());
        h.execute(&w, ImportModel::from_mesh("boss", cube(Point3::new(-5.0, -5.0, 0.0), Point3::new(5.0, 5.0, 30.0))));
        let boss = crate::model::find_by_name(&w, "boss").expect("boss");
        let src = SrcRef::Entity("boss".into());
        let fine = CycleChoice::fine_bore(0.0, -0.3).expect("a shift");
        for (cycle, hop, stale) in [(CycleChoice::Bore, 10.0, true), (CycleChoice::Bore, 11.0, false), (CycleChoice::Bore, 40.0, false), (fine, 40.0, true)] {
            let p = holes(cycle, hop);
            let read = |mark: Option<f64>| {
                crate::model_fidelity::set(&w, &boss, mark);
                stamps(&w, &src, &p)
            };
            let marked = read(Some(crate::model_fidelity::UNKNOWN_MM));
            assert_eq!(marked, read(None), "{cycle:?}, Retract {hop}");
            assert_eq!(marked.0 != marked.1, stale, "{cycle:?}, Retract {hop}");
        }
    }

    /// A bore 1 mm in front of the block, with its holder in the air, in a folder where `copies`.
    fn job(nose_radius: f64, copies: bool) -> (World, History) {
        let (w, mut h) = world(&Tool { nose_radius, ..bar() });
        h.execute(&w, ImportModel::from_mesh("part", cube(Point3::new(-40.0, -25.0, 0.0), Point3::new(40.0, 25.0, 6.0))));
        let mut p = holes(CycleChoice::Bore, 40.0);
        if let OpParams::Drill { holes, .. } = &mut p {
            *holes = [-20.0, 20.0].map(|x| Hole { xy: Point2::new(x, 36.0), radius: 5.0, entry_z: 5.0, floor_z: 2.0, through: false, stepped: false }).to_vec();
        }
        h.execute(&w, CreateOperation::new(&w, "Op", "T", SrcRef::Entity("part".into()), p).expect("create"));
        if copies {
            let row = PatternKind::Linear { dir: [0.0, 1.0, 0.0], count: 2, spacing: 12.0 };
            h.execute(&w, CreatePatternFolder::new(&w, &row, Default::default(), &["Op".to_owned()]).expect("folder"));
        }
        (w, h)
    }

    fn stamps_of_op(w: &World) -> (u64, u64) {
        let op = crate::model::operation_of(w, &crate::model::find_by_name(w, "Op").expect("Op")).expect("operation");
        stamps(w, &op.src, &op.params)
    }

    /// The bands over the bar are read at each copy too, on a rapid straight down as well: a high Retract says nothing about them.
    #[test]
    fn a_bar_with_a_nose_in_a_folder_reads_stale() {
        for (nose, copies, stale) in [(0.4, true, true), (0.0, true, false), (0.4, false, false)] {
            let (now, before) = stamps_of_op(&job(nose, copies).0);
            assert_eq!(now != before, stale, "nose {nose}, copies {copies}");
        }
    }

    #[test]
    fn a_path_saved_before_the_fix_reads_stale_one_time_and_does_not_post() {
        let (w, mut h) = job(0.4, true);
        h.execute(&w, GenerateOperation::new(&w, "Op").expect("generate"));
        let (now, before) = stamps_of_op(&w);
        let path = std::env::temp_dir().join(format!("camcraft-9059-{}.camproj", std::process::id()));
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
        assert_eq!(status(&load(&text)), OpStatus::Ok, "a path of this build is current");
        let old = load(&text.replace(&stamp, &format!("\"stamp\": {before}")));
        let _ = std::fs::remove_file(&path);
        assert_eq!(status(&old), OpStatus::Stale);
        let err = crate::posting::post_setup_unwritten(&old).map(|_| ()).expect_err("a stale path does not post");
        assert!(err.contains("Op: inputs moved since generation"), "{err}");
        History::default().execute(&old, GenerateOperation::new(&old, "Op").expect("generate"));
        assert_eq!(status(&old), OpStatus::Ok, "one time");
        assert!(crate::posting::post_setup_unwritten(&old).is_ok());
    }
}

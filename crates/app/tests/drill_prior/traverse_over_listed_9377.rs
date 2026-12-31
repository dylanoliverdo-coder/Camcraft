//! #9377: only a cut that the columns take off in full proves that a plate or a bar is one part. A bar that was turned thin has no proof,
//! and what a cutter with a wide head can reach is taken off at each copy of its folder.
//! Provenance: our own synthetic fixtures, specced from the jobs of the review of the PR of the issue.
//!
//! Gate map (#9377): covers app::rest (cut_reading, on_the_table, one_part, reach_box), app::operation (blocks_beside, blocks_unread).

use camcraft_app::commands::SetSetupPost;
use camcraft_app::schema::{PostRef, ToolDef, Toolpath};
use camcraft_app::tools::ToolKind;

use super::*;

#[path = "older_readers_9809.rs"]
mod older_readers;

/// How Setup1 cuts the bar of 60 mm.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Bar {
    Whole,
    /// Turned to 40 mm.
    Turned,
    /// Two flats, 40 mm apart.
    Milled,
}

const ROUND: StockShape = StockShape::Cylinder { diameter: 60.0, height: 30.0 };

/// The cuts of Setup1.
fn first_cuts(cut: Bar) -> &'static [&'static str] {
    match cut {
        Bar::Whole => &[],
        Bar::Turned => &["Turn"],
        Bar::Milled => &["Flat", "Flat2"],
    }
}

/// A bar of 60 x 30 in a mill-turn whose head tilts, with the cut of Setup1.
fn bar_in_setup1(cut: Bar, kind: Option<&str>) -> Doc {
    let round = ROUND;
    let mut d = Doc::carrying(None, round.clone(), Default::default());
    let w = &d.world;
    let text = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/machines/tilthead.mch")).expect("machine");
    let mut machine = camcraft_app::machine::parse_mch(&text).expect("machine");
    if let Some(kind) = kind {
        machine.kind = Some(kind.into());
        d.history.execute(w, LoadMachine::new(w, "millturn.mch".into(), Some(machine)).expect("machine"));
    }
    d.activate("Setup1");
    match cut {
        Bar::Whole => {}
        Bar::Turned => {
            let w = &d.world;
            d.history.execute(w, ImportModel::from_mesh("thin", camcraft_app::geometry::cylinder(40.0, 30.0, 64)));
            d.history.execute(w, AddTool::new(w, "Insert", catalog_tool("TN-1600-0R8")).expect("tool"));
            let rough = OpParams::ProfileRough {
                tolerance: 0.05,
                clearance_z: Height::fixed(40.0),
                top_z: Height::fixed(30.0),
                bottom_z: Height::fixed(0.0),
                stepdown: 1.0,
                stock_to_leave: 0.0,
                feed: 150.0,
                plunge_feed: 80.0,
                picks: Default::default(),
            };
            d.history.execute(w, SetSetupPost::new(w, "Setup1", Some(PostRef::Named("Fanuc Lathe".into()))).expect("post"));
            d.add("Turn", "Insert", SrcRef::Entity("thin".into()), rough);
        }
        Bar::Milled => {
            for (name, y) in [("Flat", -27.5), ("Flat2", 27.5)] {
                let mut slot = slot_across(y, 45.0);
                if let OpParams::Slot { width, bottom_z, .. } = &mut slot {
                    (*width, *bottom_z) = (15.0, Height::fixed(0.0));
                }
                d.add(name, "Mill", SrcRef::Stock, slot);
            }
        }
    }
    d
}

/// [`bar_in_setup1`]. Setup2 has its own stock in the same hold, and a slot with a copy `apart` beside it. Then a disc with the tool along Y-.
fn bar(cut: Bar, apart: f64, clearance: f64) -> Doc {
    let mut d = bar_in_setup1(cut, Some("mill-turn"));
    stock_from(&mut d, "Setup2", StockSource::Own);
    d.activate("Setup2");
    d.declare(ROUND);
    d.add("Slot", "Mill", SrcRef::Stock, slot_across(0.0, 15.0));
    let w = &d.world;
    let kind = PatternKind::Linear { dir: [0.0, -1.0, 0.0], count: 2, spacing: apart };
    d.history.execute(w, CreatePatternFolder::new(w, &kind, Default::default(), &["Slot".to_owned()]).expect("folder"));
    d.generate("Slot");
    tilted_disc(&mut d, clearance);
    // The first cuts are beside a block more than before.
    first_cuts(cut).iter().chain(&["Slot", "Disc"]).for_each(|op| d.generate(op));
    d
}

/// A part of 40 mm does not go over a place 45 beside it. The columns take a turned bar as cut in one strip only, so it went over the place of the copy as before, and the program posted under a
/// second bar.
#[test]
fn a_bar_that_was_turned_thin_is_no_proof() {
    for (cut, clearance, want) in [
        (Bar::Whole, 65.0, None),
        (Bar::Milled, 65.0, Some(75.0)),
        (Bar::Turned, 65.0, Some(75.0)),
        (Bar::Turned, 90.0, None),
    ] {
        let d = bar(cut, 45.0, clearance);
        assert_eq!((verdict(&d, "Disc").0, live(&d, "Disc")), (want, want), "{cut:?}, clearance {clearance}");
    }
    // The text says "one part" only where the uncut bar goes over the two places.
    for (apart, named) in [(45.0, true), (80.0, false)] {
        let d = bar(Bar::Turned, apart, 65.0);
        // The two setups have a post each, so each one has a file. A refusal writes none.
        let out = std::env::temp_dir().join(format!("turned-9377-{}-{apart}.nc", std::process::id()));
        let why = posting::post_mounts(&d.world, &out).expect_err("held");
        assert!(why.contains("under the stock top"), "{apart}: {why}");
        assert_eq!(why.contains("the cut of 'Turn' in an earlier setup cannot be followed"), named, "{apart}: {why}");
        assert_eq!(why.contains("raise the clearance height"), !named, "{apart}: {why}");
    }
}

/// The two sides of a block of 40 mm, each one cut by a T-slot cutter: 18 mm are left for sure, and the last slot has a copy 20.001
/// beside it. With the cut on one side only, 29 mm are left.
#[test]
fn a_cut_that_no_column_follows_counts_at_each_copy() {
    for (both, top) in [(true, Some(40.001)), (false, None)] {
        let block = StockShape::Box { dx: 100.0, dy: 40.0, dz: 15.0 };
        let mut d = Doc::carrying(None, block, Default::default());
        let w = &d.world;
        let machine = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/machines/tilthead.mch");
        d.history.execute(w, LoadMachine::from_file(w, std::path::Path::new(machine)).expect("machine"));
        // Nothing is cut out of a model here, so no copy asks for one.
        d.history.execute(w, DeleteEntity::new(w, "part").expect("the model"));
        d.activate("Setup1");
        undercut(&mut d, 19.0, (15.0, 0.0), 14.0, 14.0);
        if both {
            for op in ["Neck", "Under"] {
                let w = &d.world;
                let kind = PatternKind::Linear { dir: [0.0, -1.0, 0.0], count: 2, spacing: 38.0 };
                d.history.execute(w, CreatePatternFolder::new(w, &kind, Default::default(), &[op.to_owned()]).expect("folder"));
            }
            ["Neck", "Under"].into_iter().for_each(|op| d.generate(op));
        }
        d.activate("Setup2");
        two_slots(&mut d, "Slot");
        tilted_disc(&mut d, 30.0);
        ["Neck", "Under", "Slot", "Disc"].into_iter().for_each(|op| d.generate(op));
        let what = format!("the cut at each side: {both}");
        match top {
            Some(top) => {
                held(&what, &d, "Disc", top);
                let why = verdict(&d, "Disc").1.expect_err("held");
                assert!(why.contains("'Under' in an earlier setup cannot be followed"), "{why}");
            }
            None => posts(&what, &d, "Disc"),
        }
    }
}

/// What the trims of Setup1 become after they are generated. Such a job is not made in the usual way here: the read must refuse it.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Becomes {
    Same,
    Tool(ToolKind),
    /// The work turns to an angle.
    Turned,
}

/// The block is 100 x 40, and the slot of Setup3 has a copy 20.001 beside it. With one side cut off by a mill, 25 mm are left: one part.
/// After a cut that is not on the list there is no proof. A reamer cuts from its tip on, and the columns begin at the end of its lead.
#[test]
fn a_cut_that_the_columns_take_too_small_is_no_proof() {
    use StockSource::{FromPrevious, Own};
    let second = Some(40.001);
    for (cut, becomes, want) in [
        (Cut::OneSide, Becomes::Same, None),
        (Cut::OneSide, Becomes::Tool(ToolKind::Torch), second),
        (Cut::Narrow, Becomes::Tool(ToolKind::Torch), second),
        (Cut::OneSide, Becomes::Tool(ToolKind::Turning), second),
        (Cut::OneSide, Becomes::Turned, second),
        (Cut::Narrow, Becomes::Same, second),
        (Cut::Narrow, Becomes::Tool(ToolKind::Reamer), second),
    ] {
        for from in [Own, FromPrevious] {
            let mut d = with_setup3();
            let w = &d.world;
            d.history.execute(w, AddTool::new(w, "Cutter", catalog_tool("EM-0600-4FL")).expect("tool"));
            d.activate("Setup1");
            // A cut that the simulation counts keeps Setup1 in a chain of carries.
            d.add("First", "Mill", SrcRef::Stock, slot_across(0.0, 10.0));
            trims(&mut d, cut, "Cutter");
            for setup in ["Setup2", "Setup3"] {
                stock_from(&mut d, setup, from);
                if from == Own {
                    d.activate(setup);
                    d.declare(StockShape::Box { dx: 100.0, dy: 40.0, dz: 30.0 });
                }
            }
            let find = |name: &str| model::find_by_name(&d.world, name).expect("entity");
            match becomes {
                Becomes::Same => {}
                Becomes::Tool(kind) => find("Cutter").entity_view(&d.world).get::<&mut ToolDef>(|t| {
                    t.tool.kind = kind;
                    if kind == ToolKind::Reamer {
                        (t.tool.tip_diameter, t.tool.tip_angle) = (4.0, 3.0);
                    }
                }),
                Becomes::Turned => find("Trim").entity_view(&d.world).get::<&mut Toolpath>(|t| {
                    let mut path = t.path.clone();
                    path.moves.iter_mut().for_each(|m| m.rotary = Some(90.0));
                    *t = Toolpath::new(path, t.warnings.clone());
                }),
            }
            assert_eq!(disc_in_setup3(&mut d), (want, want), "{cut:?}, {becomes:?}, the stock of the later setups {from:?}");
        }
    }
}

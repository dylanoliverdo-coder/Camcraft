//! #10010: a setup between the cut and the vise has its own stock in the same hold, and nobody picked it.
//! It does not move the part, so the cut of Setup1 is in the part that Setup3 holds. The vise was set as
//! deep as that cut under the part, and an outline 1 mm into the real jaws posted.
//! Provenance: our own fixtures.

use super::*;
use camcraft_app::commands::{CommandError, EditOperationParams, MoveFixture, SetSetupMachine, SetSetupStockSource};
use camcraft_app::operation::{KindInfo, seed_params};
use camcraft_app::seat_check::Finding;
use camcraft_app::setup_stock::{self, StockSource};

#[path = "behind_clip_chains.rs"]
mod chains;
#[path = "behind_clip_grid.rs"]
mod grid;
#[path = "behind_clip_holds.rs"]
mod steel;
#[path = "behind_clip_leads.rs"]
mod leads;
#[path = "behind_clip_back.rs"]
mod back;
#[path = "behind_clip_machines.rs"]
mod machines;
#[path = "behind_clip_near.rs"]
mod near;
#[path = "behind_clip_no_cut.rs"]
mod no_cut;
#[path = "behind_clip_straps.rs"]
mod straps;
#[path = "behind_clip_steps.rs"]
mod steps;
#[path = "behind_clip_readers.rs"]
mod readers;

/// What the setup between is.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Mid {
    /// There is none.
    None,
    /// The copy of the block that a new setup gets.
    Copy,
    /// The same block, set by hand.
    Equal,
    /// A block 35 high, set by hand.
    Higher,
    /// The block as Setup1 leaves it, 27 high: the clip and the cut end at the same Z.
    Faced,
    Probe,
    /// Its one cut is off.
    Off,
    /// A cut to Z 26.
    Cuts,
    /// A hole, and no face: the usual second setup in the same hold.
    Drills,
    /// Two empty setups.
    Two,
    /// Its own stock is picked: another part lies there.
    Picked,
    /// It is on another machine.
    Other,
}

const EACH: [Mid; 10] = [Mid::None, Mid::Copy, Mid::Equal, Mid::Higher, Mid::Faced, Mid::Probe, Mid::Off, Mid::Cuts, Mid::Drills, Mid::Two];

/// Setup1 faces the block (Z 0 to 29) to Z 27, and Setup3 turns the part over: there the uncut block starts at
/// Z -3 and the part that comes in at Z -1.
fn job_with(mid: Mid) -> (World, History) {
    job_after(mid, |_| {})
}

/// The same, and `first` comes before the first cut. A fixture that is tagged there marks no operation for a review.
fn job_after(mid: Mid, first: impl FnOnce(&mut steel::Job)) -> (World, History) {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(-30.0, -24.0, 0.0), Point3::new(30.0, 24.0, 26.0))));
    h.execute(&world, SetStock::new(&world, RAW, Location::default()).expect("stock"));
    for name in [TOOL, "PRB-0400", "DR-0400"] {
        let tool = catalog().into_iter().find(|(n, _)| *n == name).map(|(_, t)| t).expect("tool");
        h.execute(&world, AddTool::new(&world, name, tool).expect("tool"));
    }
    let between: &[&str] = match mid {
        Mid::None => &[],
        Mid::Two => &["Setup2", "Setup2b"],
        _ => &["Setup2"],
    };
    let mut before = None;
    for name in ["Setup1"].iter().chain(between).chain(&["Setup3"]) {
        h.execute(&world, CreateSetup::new(&world, Some(name), before).expect(name));
        before = Some(name);
    }
    h.execute(&world, AlignPartToSetup::preset(&world, "Setup3", AlignPreset::FlipX).expect("turn"));
    let mut j = (world, h);
    first(&mut j);
    let (world, mut h) = j;
    activate(&world, &mut h, "Setup1");
    op(&world, &mut h, "Top", SrcRef::Stock, face(27.0));
    if mid != Mid::None {
        activate(&world, &mut h, "Setup2");
    }
    let block = |h: &mut History, dz: f64| h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 64.0, dy: 53.72, dz }, Location::default()).expect("a block"));
    match mid {
        Mid::Equal => block(&mut h, 29.0),
        Mid::Higher => block(&mut h, 35.0),
        Mid::Faced => block(&mut h, 27.0),
        Mid::Cuts => op(&world, &mut h, "Second", SrcRef::Stock, face(26.0)),
        Mid::Drills => {
            let hole = steel::hole(2.0, 0.0, (29.0, 26.5));
            h.execute(&world, CreateOperation::new(&world, "Hole", "DR-0400", SrcRef::Stock, hole).expect("a hole"));
            h.execute(&world, GenerateOperation::new(&world, "Hole").expect("its path"));
        }
        Mid::Off => {
            let off = CreateOperation::new(&world, "Off", TOOL, SrcRef::Stock, face(26.0)).expect("a Face");
            h.execute(&world, off);
            h.execute(&world, EditOperationParams::with_suppressed(&world, "Off", true).expect("off"));
        }
        Mid::Probe => {
            let mut p = KindInfo::ALL.iter().position(|k| k.label == "Probe").map(seed_params).expect("a probe kind");
            let OpParams::Probe { target, clearance_z, .. } = &mut p else { panic!("a probe") };
            (*target, *clearance_z) = ([0.0, 0.0, 27.0], Height::fixed(60.0));
            h.execute(&world, CreateOperation::new(&world, "Probe", "PRB-0400", SrcRef::Stock, p).expect("a probe"));
            h.execute(&world, GenerateOperation::new(&world, "Probe").expect("its path"));
        }
        Mid::Picked => assert!(pick(&world, &mut h, "Setup2", StockSource::Own)),
        Mid::Other => h.execute(&world, SetSetupMachine::builtin(&world, "Setup2", "Tormach 770M").expect("a machine")),
        Mid::None | Mid::Copy | Mid::Two => {}
    }
    activate(&world, &mut h, "Setup3");
    (world, h)
}

/// The source by hand. A pick of the one that is in force needs a detour. `false`: the program refuses it.
fn pick(world: &World, h: &mut History, setup: &str, source: StockSource) -> bool {
    let other = if source == StockSource::Own { StockSource::FromPrevious } else { StockSource::Own };
    for s in [source, other, source] {
        if setup_stock::stored(world, setup) != Some(source) && let Ok(cmd) = SetSetupStockSource::new(world, setup, s) {
            h.execute(world, cmd);
        }
    }
    let says = if source == StockSource::Own { setup_stock::stored(world, setup) } else { setup_stock::effective(world, setup) };
    says == Some(source)
}

fn fit3(world: &World) -> Result<InsertVise, CommandError> {
    InsertVise::new(world, &low_vise(12.0), Some("Setup3"), VisePlacement::FitStockTurned(0.0))
}

fn outline(world: &World, h: &mut History, bottom: f64) {
    op(world, h, "Outline", part(), contour(26.0, bottom));
}

/// Each path again.
fn again(world: &World, h: &mut History) {
    for (op, e) in camcraft_app::setup::operation_order(world) {
        if model::operation_of(world, &e).is_some_and(|o| !o.suppressed) {
            h.execute(world, GenerateOperation::new(world, &op).unwrap_or_else(|e| panic!("{op}: {e}")));
        }
    }
}

/// The findings that hold the vise of Setup3.
fn holds(world: &World) -> Vec<Finding> {
    seat_check::findings(world).into_iter().filter(|f| f.level == Level::Hold && f.setup == "Setup3").collect()
}

/// The lowest Z of the part in Setup3, as the program simulation brings it in.
fn low(world: &World) -> f64 {
    setup_stock::incoming(world, "Setup3").expect("a body").min[2]
}

#[test]
fn the_vise_stands_under_the_part_that_the_program_brings_in() {
    for mid in EACH {
        let (world, mut h) = job_with(mid);
        let cmd = fit3(&world).unwrap_or_else(|e| panic!("{mid:?}: {e}"));
        let (z, name) = (seat(&cmd).0, cmd.name().to_owned());
        assert!(near(z, low(&world)), "{mid:?}: vise at Z {z}, the part starts at Z {}", low(&world));
        h.execute(&world, cmd);
        assert!(holds(&world).is_empty(), "{mid:?}: {:?}", holds(&world));
        // The jaws reach 12 mm over it. 1 mm over them is clear, and 1 mm under their top is steel.
        outline(&world, &mut h, z + 13.0);
        let post = || posting::post_setup_unwritten(&world).err().map(|e| e.to_string());
        // The rest chain reads the block of Setup2 where that is another one, or where Setup2 cuts. A hold by it
        // stands as before, and its line names the way out.
        let why = post().filter(|_| mid != Mid::Probe);
        assert_eq!(why.is_some(), matches!(mid, Mid::Higher | Mid::Drills), "{mid:?}: {why:?}");
        if let Some(why) = why {
            assert!(why.contains("let 'Setup2' take what 'Setup1' leaves behind"), "{mid:?}: {why}");
            if why.contains("set the stock of 'Setup2' to the one of 'Setup1'") {
                activate(&world, &mut h, "Setup2");
                h.execute(&world, SetStock::new(&world, RAW, Location::default()).expect("the block"));
                activate(&world, &mut h, "Setup3");
            }
            assert!(pick(&world, &mut h, "Setup2", StockSource::FromPrevious));
            again(&world, &mut h);
            assert_eq!(post(), None, "{mid:?}, after the way out");
            assert!(near(pose(&world, &name).z, z), "{mid:?}: the vise did not move");
        } else {
            // The probe is judged against the finished part, and holds the post for itself.
            assert!(post().is_none_or(|w| mid == Mid::Probe && !w.contains("Vise")), "{mid:?}: {:?}", post());
        }
        h.execute(&world, EditOperationParams::new(&world, "Outline", contour(26.0, z + 11.0)).expect("deeper"));
        h.execute(&world, GenerateOperation::new(&world, "Outline").expect("again"));
        let why = posting::post_setup_unwritten(&world).err().map(|e| e.to_string()).unwrap_or_else(|| panic!("{mid:?}: a cut in the jaws posts"));
        assert!(why.contains("strikes a fixture"), "{mid:?}: {why}");
    }
}

/// The own stock is picked: another part lies in Setup2, and no cut of Setup1 is in it (#9854).
#[test]
fn a_picked_own_stock_is_a_whole_block() {
    let (world, _) = job_with(Mid::Picked);
    assert!(near(seat(&fit3(&world).expect("fits")).0, -3.0));
    let held = held_stock::rough(&world, Some("Setup3")).expect("known").expect("taken over");
    assert!(near(held.whole().expect("a box").min.z, -3.0));
}

/// The empty Setup2 on another machine: no cut goes with the part to that machine or back (#404), so no path is made
/// and nothing posts. Back on the first machine the fit says so by name. Where Setup3 is on the second one too, the vise
/// stands at the own block of Setup2, as on `main`.
#[test]
fn an_empty_setup_on_another_machine_is_no_way_for_the_cut() {
    for both in [false, true] {
        let (world, mut h) = job_with(Mid::Other);
        if both {
            h.execute(&world, SetSetupMachine::builtin(&world, "Setup3", "Tormach 770M").expect("a machine"));
        }
        match fit3(&world) {
            Ok(cmd) => assert!(both && near(seat(&cmd).0, -3.0), "{both}: {}", seat(&cmd).0),
            Err(why) => assert!(!both && why.to_string().contains("different machines") && why.to_string().contains("Setup3"), "{both}: {why}"),
        }
        h.execute(&world, CreateOperation::new(&world, "Outline", TOOL, part(), contour(26.0, 13.0)).expect("an outline"));
        let why = GenerateOperation::new(&world, "Outline").err().map(|e| e.to_string()).expect("no path");
        assert!(why.contains("different machines"), "{both}: {why}");
        assert!(posting::post_setup_unwritten(&world).is_err());
    }
}

/// Setup2 cuts its own stock on another machine, and Setup3 is there too: another part starts on that machine, and
/// the vise fits to it. Back on the first machine nobody knows which part lies there, and the fit says so.
#[test]
fn a_cut_on_another_machine_starts_there_and_a_way_back_is_not_known() {
    for back in [false, true] {
        let (world, mut h) = job_with(Mid::Two);
        let there: &[&str] = if back { &["Setup2"] } else { &["Setup2", "Setup2b", "Setup3"] };
        for s in there {
            h.execute(&world, SetSetupMachine::builtin(&world, s, "Tormach 770M").expect("a machine"));
        }
        for (s, name) in [("Setup2", "Second"), ("Setup2b", "Third")] {
            activate(&world, &mut h, s);
            op(&world, &mut h, name, SrcRef::Stock, face(26.0));
        }
        activate(&world, &mut h, "Setup3");
        match fit3(&world) {
            Ok(cmd) => assert!(!back && near(seat(&cmd).0, 0.0), "{back}: {}", seat(&cmd).0),
            Err(why) => assert!(back && why.to_string().contains("different machines"), "{back}: {why}"),
        }
        if back {
            // The way out: the own stock of that setup is picked, so another part lies there.
            assert!(pick(&world, &mut h, "Setup2b", StockSource::Own));
            h.execute(&world, GenerateOperation::new(&world, "Third").expect("again"));
            assert!(near(seat(&fit3(&world).expect("fits")).0, 0.0));
        }
    }
}

/// A project that was saved with the vise under the uncut block of Setup2.
#[test]
fn a_saved_vise_at_the_wrong_height_is_named_and_one_press_seats_it() {
    for mid in EACH {
        let (world, mut h) = job_with(mid);
        let right = fit3(&world).expect("fits");
        let (z, name) = (seat(&right).0, right.name().to_owned());
        h.execute(&world, right);
        let was = pose(&world, &name);
        let wrong = if mid == Mid::Higher { -9.0 } else { -3.0 };
        h.execute(&world, MoveFixture::new(&world, &name, at(was.x, was.y, wrong)).expect("as it was"));
        outline(&world, &mut h, z + 11.0);
        // Opened again: the same words, and the vise did not move by itself.
        let opened = new_world();
        project::open(&opened, &project::save_text(&world).expect("save")).expect("open");
        let world = opened;
        let mut h = History::default();
        assert!(near(pose(&world, &name).z, wrong), "{mid:?}");
        let [f] = &holds(&world)[..] else { panic!("{mid:?}: {:?}", holds(&world)) };
        let text = f.text();
        assert!(f.fixture == name && f.seats() && text.contains(&format!("{:.3} mm", z - wrong)), "{mid:?}: {text}");
        assert!(text.contains("seat it on the stock") || text.contains("Seat"), "{mid:?}: what to press: {text}");
        let why = posting::post_setup_unwritten(&world).expect_err("held").to_string();
        assert!(why.contains(&name), "{mid:?}: {why}");
        // One press, one undo step.
        h.execute(&world, SeatFixture::new(&world, &name).expect("the press"));
        assert!(near(pose(&world, &name).z, z) && holds(&world).is_empty(), "{mid:?}: {:?}", holds(&world));
        let why = posting::post_setup_unwritten(&world).expect_err("1 mm in the jaws").to_string();
        assert!(why.contains("strikes a fixture"), "{mid:?}: {why}");
        assert!(h.undo(&world) && near(pose(&world, &name).z, wrong) && holds(&world).len() == 1);
    }
}

/// The face of Setup1 goes deeper after the fit: the kept answer is not used.
#[test]
fn a_deeper_cut_before_the_clip_is_judged_again() {
    for mid in [Mid::Copy, Mid::Higher, Mid::Two] {
        let (world, mut h) = job_with(mid);
        let cmd = fit3(&world).expect("fits");
        h.execute(&world, cmd);
        outline(&world, &mut h, 12.5);
        let _ = posting::post_setup_unwritten(&world);
        h.execute(&world, EditOperationParams::new(&world, "Top", face(26.0)).expect("deeper"));
        // It waits for the path of the cut before the clip.
        assert!(held_stock::waits(&world, "Setup3").is_some_and(|op| op == "Top"), "{mid:?}");
        for op in ["Top", "Outline"] {
            h.execute(&world, GenerateOperation::new(&world, op).expect(op));
        }
        assert_eq!(holds(&world).len(), 1, "{mid:?}");
        assert!(posting::post_setup_unwritten(&world).is_err(), "{mid:?}: the vise is 1 mm under the part");
    }
}

/// The word of the user for a seat ends when the cut before the clip changes.
#[test]
fn the_sum_of_the_stock_has_the_cut_before_the_clip() {
    let (world, mut h) = job_with(Mid::Copy);
    let before = held_stock::signature(&world, "Setup3").expect("a sum");
    h.execute(&world, EditOperationParams::new(&world, "Top", face(26.0)).expect("deeper"));
    h.execute(&world, GenerateOperation::new(&world, "Top").expect("again"));
    assert_ne!(Some(before), held_stock::signature(&world, "Setup3"));
}

/// A command does not read more than it did: one post judges the document one time.
#[test]
fn the_way_past_the_clip_is_read_once() {
    let (world, mut h) = job_with(Mid::Equal);
    let cmd = fit3(&world).expect("fits");
    let undo = cmd.name().to_owned();
    h.execute(&world, cmd);
    outline(&world, &mut h, 12.5);
    let before = seat_check::judgements();
    assert!(posting::post_setup_unwritten(&world).is_ok());
    let _ = posting::post_setup_unwritten(&world);
    assert_eq!(seat_check::judgements() - before, 1, "{undo}");
}

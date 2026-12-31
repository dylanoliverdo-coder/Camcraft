//! What "unused" is, and the removal as one undo step. Our own tests.

use super::{remove, unused};
use crate::commands::{AddTool, CreateSetup, History, LoadMachine, SetPartInSpindle, SetTableStation};
use crate::part_in_spindle::{ApproachSide, Holding, SpindleDir, TableStation};
use crate::tools::catalog;
use crate::world::new_world;
use flecs_ecs::prelude::World;

fn document() -> (World, History) {
    let (world, mut h) = (new_world(), History::default());
    h.execute(&world, CreateSetup::new(&world, None, None).expect("Setup1"));
    for name in ["EM-0600-4FL", "EM-0800-4FL", "EM-1000-4FL"] {
        let (_, tool) = catalog().into_iter().find(|(n, _)| *n == name).expect("in the catalog");
        h.execute(&world, AddTool::new(&world, name, tool).expect("added"));
    }
    (world, h)
}

#[test]
fn unused_tools_go_and_come_back_in_one_step_with_their_numbers() {
    let (world, mut h) = document();
    let all = unused(&world);
    assert_eq!(all, ["EM-0600-4FL", "EM-0800-4FL", "EM-1000-4FL"]);
    let numbers = |w: &World| all.iter().map(|n| crate::tool_numbers::number_of(w, n)).collect::<Vec<_>>();
    let before = numbers(&world);
    let done = h.done_len();
    h.execute(&world, remove(&world, &all[1..]).expect("removed"));
    assert_eq!(unused(&world), ["EM-0600-4FL"]);
    assert_eq!(h.done_len(), done + 1, "one undo step");
    assert_eq!(numbers(&world)[0], before[0], "the tool that stays keeps its number");
    assert!(h.undo(&world));
    assert_eq!((unused(&world), numbers(&world)), (all.clone(), before));
}

#[test]
fn a_table_station_uses_its_tool() {
    let (world, mut h) = document();
    let mill = crate::machine::Machine { model: "TestBench mill".into(), kind: Some("mill".into()), spindle_max: Some(10000.0), ..Default::default() };
    h.execute(&world, LoadMachine::new(&world, "mill.mch".into(), Some(mill)).expect("mill"));
    let holding = Holding { h_register: 255, stick_out: 40.0, collet_od: 30.0 };
    h.execute(&world, SetPartInSpindle::new(&world, "Setup1", Some(holding)).expect("mode on"));
    let station = TableStation { tool: "EM-0800-4FL".into(), work_offset: 2, side: ApproachSide::PlusX, spindle: SpindleDir::M3 };
    h.execute(&world, SetTableStation::put(&world, "Setup1", station).expect("on the table"));
    assert_eq!(unused(&world), ["EM-0600-4FL", "EM-1000-4FL"]);
    // Asked for by a list from before the station: the whole removal stops.
    let why = remove(&world, &["EM-0600-4FL".to_owned(), "EM-0800-4FL".to_owned()]).err().map(|e| e.to_string()).unwrap_or_default();
    assert!(why.contains("'EM-0800-4FL' is used by the job") && why.contains("nothing was removed"), "{why}");
}

#[test]
fn a_used_or_a_gone_tool_refuses_the_whole_removal() {
    let (world, _) = document();
    for bad in ["no such tool", "Setup1"] {
        let why = remove(&world, &["EM-0600-4FL".to_owned(), bad.to_owned()]).err().map(|e| e.to_string()).unwrap_or_default();
        assert!(why.contains(bad), "{why}");
    }
    assert!(remove(&world, &[]).is_err(), "nothing to remove");
    assert_eq!(unused(&world).len(), 3);
}

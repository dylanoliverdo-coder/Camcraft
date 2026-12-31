//! A failed row says that it stops the post exactly when the post refuses the
//! job for it. Each case runs the real post beside the row: the machine in
//! use whose file is refused, the condition of a sinker burn that the machine
//! does not state, and a setup that cannot take the carried stock.
//!
//! Gate map: covers ui::egui_app::issues_card (machine_reasons, edm_reasons,
//! stock_reasons).
//! Provenance: our own tests over our own shipped examples.

use camcraft_app::commands::{AlignPartToSetup, CreateOperation, CreateSetup, EditOperationParams, GenerateOperation, SetSetupMachine, SetSetupStockSource};
use camcraft_app::machine::library::{MachineEntry, MachineSource};
use camcraft_app::operation::OpParams;
use camcraft_app::setup_stock::StockSource;
use camcraft_app::{model, posting, project, setup};

use crate::egui_app::issues_card::rows::{IssueRow, collect};
use crate::state::{CommandKind, State, UiTarget};

/// A shipped project with a path for each operation.
fn example(path: &str) -> State {
    let mut st = State::new();
    let repo = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    project::load(&st.world, &repo.join(path)).expect("the example opens");
    for (name, _) in setup::operation_order(&st.world) {
        generate(&mut st, &name);
    }
    post(&st).expect("the example posts");
    st
}

fn generate(st: &mut State, name: &str) {
    let c = GenerateOperation::new(&st.world, name).expect("a path");
    st.history.execute(&st.world, c);
    st.doc_version += 1;
}

fn post(st: &State) -> Result<(), String> {
    let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).expect("a clock").as_nanos();
    let dir = std::env::temp_dir().join(format!("camcraft-agrees-{}-{stamp}", std::process::id()));
    std::fs::create_dir(&dir).expect("a folder");
    let posted = posting::post_mounts(&st.world, &dir.join("JOB.nc")).map(|_| ()).map_err(|e| e.to_string());
    let _ = std::fs::remove_dir_all(&dir);
    posted
}

#[track_caller]
fn row(st: &State, part: &str) -> IssueRow {
    let rows = collect(st);
    rows.iter().find(|r| r.cause.contains(part)).unwrap_or_else(|| panic!("{part}: {rows:?}")).clone()
}

/// The first part, with `n` setups.
fn with_setups(n: usize) -> State {
    let mut st = example("examples/first-part.camproj");
    for _ in 0..n {
        let c = CreateSetup::new(&st.world, None, None).expect("a setup");
        st.history.execute(&st.world, c);
    }
    st
}

#[test]
fn a_refused_file_of_the_machine_in_use_does_not_stop_the_post() {
    let mut st = example("examples/catalog/edm/sinker/sinker.camproj");
    let (mounted, machine) = camcraft_app::machine::of(&st.world);
    assert!(machine.is_some(), "the job holds its machine");
    let source = MachineSource::File(mounted.into());
    let broken = MachineEntry::from_text("Broken", source, "{ not a machine");
    st.machines_pane.list = Some(std::sync::Arc::new(vec![broken]));
    st.machines_pane.selected = Some(0);
    let row = row(&st, "Machine Broken refused");
    post(&st).expect("the job posts with the machine that it holds");
    assert!(!row.say.stops && row.cause.contains("does not stop the post"), "{row:?}");
}

#[test]
fn a_burn_condition_that_the_machine_does_not_state_stops_the_post() {
    const ROW: &str = "states no condition with id";
    let mut st = example("examples/catalog/edm/sinker/sinker.camproj");
    st.ui_target = UiTarget::Operation("Rough burn".into());
    st.sync_ops_ui();
    let OpParams::SinkerBurn(p) = &mut st.op_ui.params else { panic!("a sinker burn") };
    p.condition = "NOPE".into();
    assert!(row(&st, ROW).say.stops, "typed on the page: Post takes it first");
    assert!(st.flush_open_page("Post"), "{}", st.status);
    post(&st).expect_err("the edit is in the job, and no path is made for it");
    assert!(GenerateOperation::new(&st.world, "Rough burn").is_err(), "nor can one be made");
    assert!(row(&st, ROW).say.stops);
    let off = EditOperationParams::with_suppressed(&st.world, "Rough burn", true).expect("suppressed");
    st.history.execute(&st.world, off);
    st.doc_version += 1;
    post(&st).expect("the other burn posts alone");
    assert!(!row(&st, ROW).say.stops, "a suppressed burn is not in the program");
}

#[test]
fn a_refused_carried_stock_stops_the_post_while_its_setup_has_an_operation() {
    const ROW: &str = "Setup2 takes what Setup1 leaves behind";
    let mut st = with_setups(2);
    let turn = AlignPartToSetup::angles(&st.world, "Setup2", [0.0, 0.0, 90.0]).expect("a turn");
    st.history.execute(&st.world, turn);
    let of = |st: &State, name: &str| model::find_by_name(&st.world, name).and_then(|e| model::operation_of(&st.world, &e)).expect("the operation");
    let face = of(&st, "Face1");
    let second = CreateOperation::new(&st.world, "Face2", &face.tool, face.src, face.params).expect("a second Face");
    st.history.execute(&st.world, second);
    assert_eq!(of(&st, "Face2").setup.as_deref(), Some("Setup2"));
    generate(&mut st, "Face2");
    post(&st).expect("Setup2 takes the stock on the same machine");
    let own = SetSetupMachine::new(&st.world, "Setup2", Some(("own.mch".into(), None))).expect("its own machine");
    st.history.execute(&st.world, own);
    st.doc_version += 1;
    post(&st).expect_err("the path of Face2 has no stock");
    assert!(GenerateOperation::new(&st.world, "Face2").is_err(), "and no other can be made");
    let found = row(&st, ROW);
    assert!(found.say.stops && !found.cause.contains("does not stop the post"), "{found:?}");
    let off = EditOperationParams::with_suppressed(&st.world, "Face2", true).expect("suppressed");
    st.history.execute(&st.world, off);
    st.doc_version += 1;
    post(&st).expect("nothing of Setup2 is in the program");
    let found = row(&st, ROW);
    assert!(!found.say.stops && found.cause.contains("does not stop the post"), "{found:?}");
}

/// Three setups: the second has no operation, and the third takes its stock
/// through it. The row of the second stops the post while the third has an
/// active operation, and only then.
#[test]
fn a_refused_carry_stops_the_post_of_a_later_setup_that_takes_its_stock_through_it() {
    const SECOND: &str = "Setup2 takes what Setup1 leaves behind";
    const THIRD: &str = "Setup3 takes what Setup2 leaves behind";
    let mut st = with_setups(3);
    for (name, deg) in [("Setup2", 90.0), ("Setup3", 180.0)] {
        let turn = AlignPartToSetup::angles(&st.world, name, [0.0, 0.0, deg]).expect("a turn");
        st.history.execute(&st.world, turn);
    }
    let face = model::find_by_name(&st.world, "Face1").and_then(|e| model::operation_of(&st.world, &e)).expect("Face1");
    let c = CreateOperation::new(&st.world, "Face3", &face.tool, face.src, face.params).expect("a Face in the third setup");
    st.history.execute(&st.world, c);
    let of = |st: &State| model::find_by_name(&st.world, "Face3").and_then(|e| model::operation_of(&st.world, &e)).expect("Face3");
    assert_eq!(of(&st).setup.as_deref(), Some("Setup3"));
    generate(&mut st, "Face3");
    post(&st).expect("the third setup takes the stock through the second");
    for name in ["Setup2", "Setup3"] {
        let own = SetSetupMachine::new(&st.world, name, Some(("own.mch".into(), None))).expect("another machine");
        st.history.execute(&st.world, own);
    }
    st.doc_version += 1;
    let why = post(&st).expect_err("the path of Face3 has no stock");
    let (second, third) = (row(&st, SECOND), row(&st, THIRD));
    assert!(third.say.stops, "{why}: {third:?}");
    assert!(second.say.stops && !second.cause.contains("does not stop the post"), "{why}: {second:?}");
    let off = EditOperationParams::with_suppressed(&st.world, "Face3", true).expect("suppressed");
    st.history.execute(&st.world, off);
    st.doc_version += 1;
    post(&st).expect("nothing of the second or the third setup is in the program");
    for part in [SECOND, THIRD] {
        let found = row(&st, part);
        assert!(!found.say.stops && found.cause.contains("does not stop the post"), "{found:?}");
    }
    // The third setup with its own stock takes nothing through the second.
    let on = EditOperationParams::with_suppressed(&st.world, "Face3", false).expect("in the program again");
    st.history.execute(&st.world, on);
    let own = SetSetupStockSource::new(&st.world, "Setup3", StockSource::Own).expect("its own stock");
    st.history.execute(&st.world, own);
    let block = model::find_by_name(&st.world, &setup::stock_entity_name(&st.world, Some("Setup1"))).expect("the stock of the first setup");
    let shape = model::stock_def_of(&st.world, &block).expect("a shape");
    let at = model::transform_of(&st.world, &block).expect("a place").pos;
    st.run(CommandKind::SetStock { shape, pos: [at.x, at.y, at.z], yaw_deg: 0.0 });
    generate(&mut st, "Face3");
    post(&st).expect("the third setup stands on its own");
    let found = row(&st, SECOND);
    assert!(!found.say.stops && found.cause.contains("does not stop the post"), "{found:?}");
}

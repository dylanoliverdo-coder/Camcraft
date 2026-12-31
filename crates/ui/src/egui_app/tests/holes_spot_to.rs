//! #897: the drill page's spot-to-diameter field - the row shows only for that cycle, it writes the
//! draft, and Apply refuses a spot to a diameter with no diameter by name. Behaviour only: labels,
//! values, commands.
use super::*;

const OP: &str = "Drill";

fn page() -> Harness<'static, ShellUi> {
    let mut h = Harness::builder()
        .with_size(Vec2::new(1600.0, 1100.0))
        .build_ui_state(frame, ShellUi::seeded());
    let st = &mut h.state_mut().state;
    rack(st, &["DR-0400"]);
    let index = camcraft_app::operation::ALL_LABELS.iter().position(|s| *s == OP).unwrap();
    st.pending.push_back(CommandKind::CreateOperation {
        name: OP.into(),
        tool: "DR-0400".into(),
        src: SrcRef::Stock,
        params: crate::operations::quick_params(index),
    });
    st.drain_actions();
    crate::actions::target(st, UiTarget::Operation(OP.into()));
    st.op_tab = super::super::op_tabs::SEC_PASSES;
    h.run_steps(3);
    h
}

fn set_cycle(h: &mut Harness<'static, ShellUi>, c: camcraft_app::drilling::CycleChoice) {
    match &mut h.state_mut().state.op_ui.params {
        OpParams::Drill { cycle, .. } => *cycle = c,
        _ => panic!("a drill page"),
    }
    h.run_steps(3);
}

#[test]
fn the_spot_diameter_row_shows_only_for_a_spot_to() {
    let _g = snapshot_guard();
    let mut h = page();
    assert_eq!(h.query_all_by_label("Spot diameter").count(), 0, "no row on a plain drill");
    set_cycle(&mut h, crate::operations::cycle_from_index(11));
    assert_eq!(h.query_all_by_label("Spot diameter").count(), 1, "text {:?}", structural::painted(&h));
    set_cycle(&mut h, camcraft_app::drilling::CycleChoice::Spot);
    assert_eq!(h.query_all_by_label("Spot diameter").count(), 0, "the row leaves with the cycle");
    // A spot cycle never pecks: the Peck depth row stays for the drilling cycles only.
    assert_eq!(h.query_all_by_label("Peck depth").count(), 0, "no peck row on a plain Spot");
    set_cycle(&mut h, crate::operations::cycle_from_index(11));
    assert_eq!(h.query_all_by_label("Peck depth").count(), 0, "no peck row on a spot to a diameter");
    set_cycle(&mut h, camcraft_app::drilling::CycleChoice::Peck);
    assert_eq!(h.query_all_by_label("Peck depth").count(), 1, "the peck row stays on a Peck cycle");
}

#[test]
fn apply_refuses_a_spot_to_with_no_diameter_and_takes_one_with_a_diameter() {
    let _g = snapshot_guard();
    let mut h = page();
    set_cycle(&mut h, crate::operations::cycle_from_index(11));
    let st = &mut h.state_mut().state;
    st.apply_operation_params(OP);
    st.drain_actions();
    assert!(st.status.contains("needs a diameter"), "refused by name: {}", st.status);

    let stated = camcraft_app::drilling::CycleChoice::SpotTo { mouth_um: 4000 };
    set_cycle(&mut h, stated);
    let st = &mut h.state_mut().state;
    st.apply_operation_params(OP);
    st.drain_actions();
    assert_eq!(st.status, format!("{OP}: 1 edit applied"));
    let e = model::find_by_name(&st.world, OP).expect("the operation");
    match model::operation_of(&st.world, &e).expect("operation").params {
        OpParams::Drill { cycle, .. } => assert_eq!(cycle, stated),
        _ => panic!("a drill operation"),
    }
}

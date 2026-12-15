//! Provenance: #6386, the rest source names read from the generator's own chain.

use super::{TOOL_RADIUS, add_op, blank, op_name, pass, set_path};
use crate::rest::{prior_digest, rest_sources};
use crate::tools::ToolKind;

#[test]
fn the_sources_are_the_cutting_operations_ahead_in_program_order() {
    let world = blank();
    add_op(&world, 0, ToolKind::EndMill, TOOL_RADIUS, vec![pass(-1.0, 1.0)]);
    let uncut = add_op(&world, 1, ToolKind::EndMill, TOOL_RADIUS, vec![]);
    add_op(&world, 2, ToolKind::Probe, TOOL_RADIUS, vec![pass(0.0, 1.0)]);
    add_op(&world, 3, ToolKind::EndMill, TOOL_RADIUS, vec![pass(1.0, 1.0)]);
    add_op(&world, 4, ToolKind::EndMill, TOOL_RADIUS, vec![pass(0.5, 1.0)]);
    let name = op_name(4);

    let got = rest_sources(&world, &name, None).expect("a plain chain reads");
    assert_eq!(got, [op_name(0), op_name(3)], "an op that cut nothing and a probe are no source");

    // The names and the digest of the stamp move together: the op that
    // starts to cut joins the list in the same step the digest moves.
    let before = prior_digest(&world, &name, None);
    set_path(&world, uncut, vec![pass(0.0, 1.0)]);
    assert_ne!(prior_digest(&world, &name, None), before);
    let got = rest_sources(&world, &name, None).expect("reads");
    assert_eq!(got, [op_name(0), op_name(1), op_name(3)]);
    // An operation behind the consumer is never a source.
    assert!(!rest_sources(&world, &op_name(0), None).expect("reads").contains(&op_name(3)));
}

#[test]
fn no_cutting_operation_ahead_gives_no_source_and_no_digest() {
    let world = blank();
    add_op(&world, 0, ToolKind::EndMill, TOOL_RADIUS, vec![]);
    add_op(&world, 1, ToolKind::EndMill, TOOL_RADIUS, vec![pass(0.0, 1.0)]);
    let name = op_name(1);
    assert_eq!(rest_sources(&world, &name, None), Ok(Vec::new()));
    assert_eq!(prior_digest(&world, &name, None), None, "the generator reads no mask either");
}

#[test]
fn a_turning_pass_ahead_is_the_refusal_the_reading_meets_not_a_name() {
    use crate::operation::{Height, OpParams};
    use crate::schema::Operation;
    let world = blank();
    let turn = add_op(&world, 0, ToolKind::EndMill, TOOL_RADIUS, vec![pass(0.0, 1.0)]);
    add_op(&world, 1, ToolKind::EndMill, TOOL_RADIUS, vec![pass(1.0, 1.0)]);
    let op = crate::model::operation_of(&world, &turn).expect("op");
    let params = OpParams::MultiPassTurning {
        tolerance: 0.01,
        clearance_z: Height::fixed(30.0),
        top_z: Height::fixed(16.0),
        bottom_z: Height::fixed(-16.0),
        stepdown: 0.5,
        stock_to_leave: 0.25,
        passes: 3,
        feed: 200.0,
        plunge_feed: 50.0,
        picks: Default::default(),
    };
    turn.entity_view(&world).set(Operation { params, ..op });
    let why = rest_sources(&world, &op_name(1), None).expect_err("a turning pass is refused, not named");
    assert!(why.contains(&op_name(0)) && why.contains("turning pass other than facing"), "{why}");
    // The same test as the verify reading's: one predicate, called by both.
    assert_eq!(crate::rest::prior_plan(&world, &op_name(1), None, TOOL_RADIUS).err(), Some(why));
    // A turning pass that cut nothing is no source and no refusal.
    set_path(&world, turn, vec![]);
    assert_eq!(rest_sources(&world, &op_name(1), None), Ok(Vec::new()));
}

#[test]
fn a_lathe_setup_refuses_a_non_facing_pass_ahead_and_a_mill_setup_names_it() {
    use crate::machine::Machine;
    let world = blank();
    add_op(&world, 0, ToolKind::EndMill, TOOL_RADIUS, vec![pass(0.0, 1.0)]);
    add_op(&world, 1, ToolKind::EndMill, TOOL_RADIUS, vec![pass(1.0, 1.0)]);
    assert_eq!(rest_sources(&world, &op_name(1), None), Ok(vec![op_name(0)]), "a mill names it");
    let lathe = Machine { kind: Some("lathe".into()), ..Default::default() };
    crate::machine::set(&world, "lathe.mch", Some(&lathe));
    let why = rest_sources(&world, &op_name(1), None).expect_err("a lathe reads no pass but a nose-cut facing");
    assert!(why.contains(&op_name(0)) && why.contains("turning pass other than facing"), "{why}");
}

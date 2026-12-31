//! The fixture laws and the clearance report by the post that writes the program (#9846, #9876).
//! Provenance: as the parent module.

use super::*;

/// Haas and Tormach write A alone and count on through 180 (#9876): steel over the upright is on the way of the
/// solver from A 178 to A -178, and not on theirs. Steel at A 90 is on their way, where the letters turn B.
#[test]
fn a_post_that_writes_a_alone_is_read_on_its_own_way() {
    let m = crate::pole_swing::tests::with_travel(a_table_with(Some("b_head")), "B", (-120.0, 120.0));
    let still = (false, 3.0);
    for kind in KINDS {
        let over = swing(kind, &[[2.0, 180.0], [-2.0, 180.0]]);
        let steel = on_the_tool(15.0, 0.0, 0.0);
        assert_eq!(struck_as(&m, &over, steel, still, true), vec![1], "{kind:?}: the joints turn back");
        assert_eq!(struck_as(&m, &over, steel, still, false), Vec::<usize>::new(), "{kind:?}: A counts on");
        let past = swing(kind, &[[70.0, 0.0], [110.0, 0.0]]);
        assert_eq!(struck_as(&m, &past, on_the_tool(15.0, 90.0, 0.0), still, false), vec![1], "{kind:?}: through A 90");
    }
}

/// The fixture clause of the gate, with the mounted post and with a script that is given at the post. The refusal
/// names the fixture.
#[test]
fn the_fixture_clause_reads_the_script_that_writes_the_program() {
    use crate::commands::{GenerateOperation, ImportModel, SelectPost, TagFixture};
    let (world, mut h, _) = seam_world();
    let steel = on_the_tool(15.0, 0.0, 0.0);
    h.execute(&world, ImportModel::from_mesh("jaw", crate::geometry::cube(steel.min, steel.max)));
    h.execute(&world, TagFixture::new(&world, "jaw", None).expect("a fixture"));
    let m = crate::pole_swing::tests::with_travel(a_table_with(Some("b_head")), "B", (-120.0, 120.0));
    machine::set(&world, "m.mch", Some(&m));
    h.execute(&world, GenerateOperation::new(&world, "OP").expect("generate"));
    let e = crate::model::find_by_name(&world, "OP").expect("op");
    let path = swing(MoveKind::Feed, &[[2.0, 180.0], [-2.0, 180.0]]);
    e.entity_view(&world).set(crate::schema::Toolpath::new(path, Vec::new()));
    let struck = |gate: crate::posting::GateReport| {
        let kinds = gate.kind_names();
        gate.problems.iter().zip(kinds).filter(|(_, k)| *k == Some("fixture")).map(|(p, _)| p.clone()).collect::<Vec<_>>()
    };
    let given = |name: &str| {
        let voice = crate::post::dialect::script_voice(crate::posting::builtin_post_text(name).expect("built in")).expect("loads");
        struck(crate::posting::verification_report_by(&world, &|_| voice))
    };
    for (post, holds) in [("Haas", false), ("Tormach PathPilot", false), ("Fanuc", true)] {
        h.execute(&world, SelectPost::new(&world, crate::schema::PostRef::Named(post.into())).expect("post"));
        let says = struck(crate::posting::verification_report(&world));
        assert_eq!(says.len(), usize::from(holds), "{post}: {says:?}");
        assert!(says.iter().all(|p| p.contains("(jaw")), "{post}: {says:?}");
        assert_eq!(given("Haas"), Vec::<String>::new(), "Haas is given, {post} is mounted");
        assert!(matches!(&given("Fanuc")[..], [one] if one.contains("(jaw")), "Fanuc is given, {post} is mounted: {:?}", given("Fanuc"));
    }
}

/// The clearance report measures the stated way only, so it does not pass a turn that the machine makes on its own way.
/// A strike on the stated way is still named. The reason follows the mounted post.
#[test]
fn the_clearance_report_says_that_a_way_of_the_machine_is_not_checked() {
    use crate::commands::{GenerateOperation, ImportModel, SelectPost, TagFixture};
    let (world, mut h, _) = seam_world();
    let far = on_the_tool(400.0, 90.0, 0.0);
    h.execute(&world, ImportModel::from_mesh("jaw", crate::geometry::cube(far.min, far.max)));
    h.execute(&world, TagFixture::new(&world, "jaw", None).expect("a fixture"));
    let e = crate::model::find_by_name(&world, "OP").expect("op");
    let mut why = |to: [f64; 2]| {
        machine::set(&world, "m.mch", Some(&endless_b_table()));
        h.execute(&world, GenerateOperation::new(&world, "OP").expect("generate"));
        e.entity_view(&world).set(crate::schema::Toolpath::new(swing(MoveKind::Feed, &[[0.0, 0.0], to]), Vec::new()));
        let report = crate::fixture_clearance::for_setup(&world, None);
        let op = report.operations.iter().find(|o| o.key == "OP").expect("the row of the operation");
        assert!(!op.entries.is_empty(), "the distances of the stated way stay: {op:?}");
        (op.not_checked_reason.clone().unwrap_or_default(), report.status)
    };
    let (said, status) = why([90.0, 90.0]);
    assert_ne!(status, crate::fixture_clearance::ClearanceStatus::Pass);
    assert!(said.starts_with("OP: ") && said.contains("on its own way is not computed"), "{said}");
    let (said, _) = why([45.0, 0.0]);
    assert!(!said.contains("on its own way") && !said.contains("not current"), "the table turns as stated: {said}");
    // Off the YZ plane a post that writes A alone refuses the poses by name, so there is no way of its own.
    machine::set(&world, "m.mch", Some(&endless_b_table()));
    let op = crate::model::operation_of(&world, &e).expect("operation");
    let across = swing(MoveKind::Feed, &[[20.0, 170.0], [20.0, -170.0]]);
    for (post, own) in [("Haas", false), ("Fanuc", true)] {
        h.execute(&world, SelectPost::new(&world, crate::schema::PostRef::Named(post.into())).expect("post"));
        let said = crate::fixture_clearance::own_way_not_checked(&world, &op, &across, "OP");
        assert_eq!(said.is_some(), own, "{post}: {said:?}");
    }
}

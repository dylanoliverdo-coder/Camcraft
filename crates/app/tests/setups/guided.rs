//! #4568: guided creation has the existing setup editor's effects in one undo step.
//! Provenance: our own setup command tests and project-file contract.

use super::{
    CreateSetup, History, Location, Point3, STOCK_NAME, SetWcsOrigin, StockShape, World, add_tool,
    at, box_stock, create_face, model, new_world, op_setup, setup, status,
};
use camcraft_app::commands::setup::guide::{SetupGuideBlock, SetupGuideDraft};
use camcraft_app::commands::{
    BoxPoint, CommandError, CreateOperation, GenerateOperation, OriginAt, SetSetupMachine,
    SetStock, place_setup_origin,
};
use camcraft_app::geometry::quat_from_yaw;
use camcraft_app::machine::library::MachineSource;
use camcraft_app::operation::{OpStatus, SrcRef};
use camcraft_app::post::cnc::Record;
use camcraft_app::posting;
use camcraft_app::schema::PostRef;
use camcraft_app::project::save_text;
use camcraft_app::setup_mount::document_machine;

fn guided_changes() -> SetupGuideDraft {
    SetupGuideDraft {
        machine: Some(MachineSource::Builtin("VMC 3-axis")),
        block: Some(SetupGuideBlock {
            size: [60.0, 60.0, 20.0],
            location: at(3.0, 4.0, 0.0),
        }),
        origin: Some(Point3::new(3.0, 4.0, 20.0)),
        ..Default::default()
    }
}

fn legacy_world() -> (World, History) {
    let world = new_world();
    let mut history = History::default();
    box_stock(&world, &mut history, 40.0, 40.0, 10.0);
    let pose = Location {
        rot: quat_from_yaw(0.7),
        ..at(1.0, 2.0, 10.0)
    };
    history.execute(&world, SetWcsOrigin::new(&world, pose).expect("legacy WCS"));
    (world, history)
}

#[test]
fn guided_later_setup_matches_the_existing_editor_and_replays_as_one_step() {
    let (world, mut history) = legacy_world();
    let (editor, mut editor_history) = legacy_world();
    for (w, h) in [(&world, &mut history), (&editor, &mut editor_history)] {
        h.execute(w, CreateSetup::new(w, None, None).expect("first setup"));
        // A stale raw cursor resolves to the first setup, but must be
        // restored as stored after undo.
        setup::set_active(w, Some("Missing".into()));
    }
    let before = save_text(&world).expect("before");
    let old_depth = history.done_len();
    let draft = guided_changes();
    assert_eq!(
        draft.finish(&world, &mut history).expect("Finish"),
        "Setup2"
    );
    assert_eq!(history.done_len(), old_depth + 1);
    assert_eq!(document_machine(&world), document_machine(&editor));

    editor_history.execute(
        &editor,
        CreateSetup::new(&editor, None, None).expect("second setup"),
    );
    editor_history.execute(
        &editor,
        SetSetupMachine::from_catalogue(&editor, "Setup2", &MachineSource::Builtin("VMC 3-axis"))
            .expect("setup-only mount"),
    );
    editor_history.execute(
        &editor,
        SetStock::new(
            &editor,
            StockShape::Box {
                dx: 60.0,
                dy: 60.0,
                dz: 20.0,
            },
            at(3.0, 4.0, 0.0),
        )
        .expect("private stock"),
    );
    editor_history.execute(
        &editor,
        SetWcsOrigin::for_setup(&editor, Some("Setup2"), at(3.0, 4.0, 20.0)).expect("private WCS"),
    );
    let after = save_text(&world).expect("after");
    assert_eq!(after, save_text(&editor).expect("existing editor"));
    assert!(history.undo(&world));
    assert_eq!(setup::stored_active(&world).as_deref(), Some("Missing"));
    assert_eq!(save_text(&world).expect("undo"), before);
    assert!(history.redo(&world));
    assert_eq!(save_text(&world).expect("redo"), after);

    for (w, h) in [(&world, &mut history), (&editor, &mut editor_history)] {
        add_tool(w, h, "EM-0400-2FL");
        create_face(w, h, "Face", 19.5);
    }
    assert_eq!(
        save_text(&world).expect("guided path"),
        save_text(&editor).expect("editor path")
    );
    assert_eq!(
        posting::stream_records(&world).expect("guided post input"),
        posting::stream_records(&editor).expect("editor post input"),
    );
}

#[test]
fn guided_first_setup_preserves_legacy_furniture_and_unassigned_operation_by_default() {
    let (world, mut history) = legacy_world();
    box_stock(&world, &mut history, 60.0, 60.0, 20.0);
    add_tool(&world, &mut history, "EM-0400-2FL");
    create_face(&world, &mut history, "Face1", 19.5);
    let stock = setup::stock_entity(&world, None).expect("stock");
    let wcs = setup::wcs_entity(&world, None).expect("WCS");
    let before = save_text(&world).expect("before");
    assert_eq!(status(&world, "Face1"), OpStatus::Ok);

    let draft = SetupGuideDraft::default();
    assert_eq!(draft.validate(&world).expect("preview"), "Setup1");
    assert_eq!(
        save_text(&world).expect("preview left document alone"),
        before
    );
    draft.finish(&world, &mut history).expect("Finish");
    assert_eq!(setup::stock_entity(&world, Some("Setup1")), Some(stock));
    assert_eq!(setup::wcs_entity(&world, Some("Setup1")), Some(wcs));
    assert_eq!(op_setup(&world, "Face1"), None);
    assert_eq!(status(&world, "Face1"), OpStatus::Ok);
    assert!(history.undo(&world));
    assert_eq!(save_text(&world).expect("undo"), before);
}

#[test]
fn guided_first_setup_edits_legacy_entities_in_place_only_after_confirmation() {
    let (world, mut history) = legacy_world();
    box_stock(&world, &mut history, 60.0, 60.0, 20.0);
    add_tool(&world, &mut history, "EM-0400-2FL");
    create_face(&world, &mut history, "Face1", 19.5);
    let stock = model::find_by_name(&world, STOCK_NAME).expect("legacy stock");
    let wcs = model::find_by_name(&world, "G54").expect("legacy WCS");
    let stock_signature = model::geometry_signature(&world, &stock);
    let before = save_text(&world).expect("before");
    let mut draft = guided_changes();
    let refusal = draft
        .finish(&world, &mut history)
        .expect_err("confirmation first");
    assert!(refusal.to_string().contains("unassigned operations"));
    assert_eq!(save_text(&world).expect("refusal"), before);

    draft.confirm_unassigned_operations = true;
    draft.block.as_mut().expect("block").size[2] = 21.0;
    draft
        .finish(&world, &mut history)
        .expect("confirmed Finish");
    assert_eq!(setup::stock_entity(&world, Some("Setup1")), Some(stock));
    assert_eq!(setup::wcs_entity(&world, Some("Setup1")), Some(wcs));
    assert_eq!(op_setup(&world, "Face1"), None);
    let pose = model::transform_of(&world, &wcs).expect("new origin");
    assert_eq!(Some(pose.pos), draft.origin);
    let replacement_signature = model::geometry_signature(&world, &stock);
    assert_ne!(replacement_signature, stock_signature);
    let after = save_text(&world).expect("after");
    assert!(history.undo(&world));
    assert_eq!(save_text(&world).expect("undo"), before);
    assert_eq!(model::geometry_signature(&world, &stock), stock_signature);
    assert!(history.redo(&world));
    assert_eq!(save_text(&world).expect("redo"), after);
    assert_eq!(
        model::geometry_signature(&world, &stock),
        replacement_signature
    );
}

#[test]
fn guided_legacy_rotated_origin_matches_the_setup_editor_and_undo_restores_the_raw_pose() {
    let editor = new_world();
    let world = new_world();
    let mut editor_history = History::default();
    let mut history = History::default();
    for (w, h) in [(&world, &mut history), (&editor, &mut editor_history)] {
        box_stock(w, h, 60.0, 60.0, 20.0);
        let pose = Location {
            // A yaw of about 33.73 degrees. Its stored result after
            // SetWcsOrigin changes by a few ulps when normalized again.
            rot: [0.0, 0.0, 0.21898459869813813, 0.7223313039400717],
            ..at(10.0, 5.0, 20.0)
        };
        h.execute(w, SetWcsOrigin::new(w, pose).expect("legacy rotated G54"));
        add_tool(w, h, "EM-0400-2FL");
        h.execute(
            w,
            CreateOperation::new(
                w,
                "Face",
                "EM-0400-2FL",
                SrcRef::Stock,
                super::face_params(),
            )
            .expect("unassigned operation"),
        );
    }
    let wcs = setup::wcs_entity(&world, None).expect("legacy G54");
    let previous = model::transform_of(&world, &wcs).expect("legacy pose");
    let before = save_text(&world).expect("before");
    let depth = history.done_len();

    // Run the Setup page's PlaceSetupOrigin path: it resolves the point,
    // keeps the existing rotation as input, then lands the named WCS edit.
    editor_history.execute(
        &editor,
        CreateSetup::new(&editor, None, None).expect("materialize Setup1"),
    );
    let origin = place_setup_origin(&editor, "Setup1", &OriginAt::StockBox(BoxPoint::Centre))
        .expect("editor origin");
    assert_eq!(origin.rot, previous.rot);
    assert_ne!(origin.pos, previous.pos);
    editor_history.execute(
        &editor,
        SetWcsOrigin::for_setup(&editor, Some("Setup1"), origin).expect("editor placement"),
    );
    let editor_wcs = setup::wcs_entity(&editor, Some("Setup1")).expect("editor G54");
    let expected = model::transform_of(&editor, &editor_wcs).expect("editor pose");
    assert_ne!(
        expected.rot, previous.rot,
        "fixture must exercise renormalization"
    );

    let mut draft = SetupGuideDraft {
        origin: Some(origin.pos),
        confirm_unassigned_operations: true,
        ..Default::default()
    };
    draft.finish(&world, &mut history).expect("Finish");
    assert_eq!(history.done_len(), depth + 1);
    assert_eq!(setup::wcs_entity(&world, Some("Setup1")), Some(wcs));
    assert_eq!(model::transform_of(&world, &wcs), Some(expected));
    assert_eq!(op_setup(&world, "Face"), None);

    assert!(history.undo(&world));
    let restored = model::transform_of(&world, &wcs).expect("restored G54");
    assert_eq!(restored.pos, previous.pos);
    assert_eq!(
        restored.rot.map(f64::to_bits),
        previous.rot.map(f64::to_bits)
    );
    assert_eq!(save_text(&world).expect("undo"), before);
    assert_eq!(history.done_len(), depth);

    draft.confirm_unassigned_operations = false;
    let error = draft
        .finish(&world, &mut history)
        .expect_err("requires confirmation");
    assert!(error.to_string().contains("unassigned operations"));
    assert_eq!(save_text(&world).expect("refusal"), before);
    assert_eq!(history.done_len(), depth);
    assert!(history.redo(&world));
    assert_eq!(model::transform_of(&world, &wcs), Some(expected));

    // Generation reads yaw and origin from the WCS, as does the post
    // stream. Compare generated paths and the complete post input.
    for (w, h) in [(&world, &mut history), (&editor, &mut editor_history)] {
        h.execute(w, GenerateOperation::new(w, "Face").expect("generate"));
        assert_eq!(status(w, "Face"), OpStatus::Ok);
    }
    let face_path = |w: &World| {
        let face = model::find_by_name(w, "Face").expect("face operation");
        model::toolpath_of(w, &face).expect("generated path").path
    };
    assert_eq!(face_path(&world), face_path(&editor));
    let records = posting::stream_records(&world).expect("guide post input");
    assert!(records.iter().any(|record| matches!(
        record,
        Record::Param { name, value } if name == "WcsYaw"
            && value.as_f64().is_some_and(|yaw| (yaw - 33.73).abs() < 0.01)
    )));
    assert_eq!(
        records,
        posting::stream_records(&editor).expect("editor post input"),
    );
}

#[test]
fn guided_finish_revalidates_and_refusal_preserves_redo() {
    let (world, mut history) = legacy_world();
    let draft = guided_changes();
    assert!(history.undo(&world)); // Queue the old WCS edit for redo.
    let before = save_text(&world).expect("before");
    let old_depth = history.done_len();
    {
        let abandoned = draft.clone();
        abandoned.validate(&world).expect("valid preview");
    } // Cancel discards only the draft.
    assert_eq!(save_text(&world).expect("cancel"), before);
    assert_eq!(history.done_len(), old_depth);
    assert!(history.can_redo());

    let invalid = SetupGuideDraft {
        origin: Some(Point3::new(f64::NAN, 0.0, 0.0)),
        ..draft.clone()
    };
    assert!(invalid.finish(&world, &mut history).is_err());
    assert_eq!(
        save_text(&world).expect("invalid origin changed nothing"),
        before
    );

    assert_eq!(draft.validate(&world).expect("still valid"), "Setup1");
    let occupied = model::spawn(&world, "G54");
    assert!(
        matches!(draft.finish(&world, &mut history), Err(CommandError::NameConflict(name)) if name == "G54")
    );
    assert_eq!(model::find_by_name(&world, "G54"), Some(occupied));
    assert!(setup::names(&world).is_empty());
    assert_eq!(history.done_len(), old_depth);
    assert!(history.can_redo());

    model::remove(&world, &occupied);
    assert_eq!(save_text(&world).expect("refusal"), before);
    assert!(history.redo(&world));
    assert!(setup::wcs_entity(&world, None).is_some());
}

#[test]
fn guided_unknown_post_is_refused_by_name_and_changes_nothing() {
    let (world, mut history) = legacy_world();
    let before = save_text(&world).expect("before");
    let draft = SetupGuideDraft {
        post: Some(PostRef::Named("No Such Post".into())),
        ..Default::default()
    };
    let Err(CommandError::Invalid(why)) = draft.finish(&world, &mut history) else {
        panic!("an unknown post must be refused");
    };
    assert!(why.contains("No Such Post") && why.contains("not in the registry"), "{why}");
    assert_eq!(save_text(&world).expect("unchanged"), before);
}

#[test]
fn guided_post_that_does_not_serve_the_machine_is_refused_by_name() {
    let (world, mut history) = legacy_world();
    let before = save_text(&world).expect("before");
    // The document's machine is a mill; a lathe post does not serve it.
    let lathe = *posting::LATHE_POSTS.first().expect("a lathe post ships");
    let own_machine = SetupGuideDraft {
        machine: Some(MachineSource::Builtin("VMC 3-axis")),
        post: Some(PostRef::Named(lathe.into())),
        confirm_unassigned_operations: true,
        ..Default::default()
    };
    let followed = SetupGuideDraft {
        machine: None,
        ..own_machine.clone()
    };
    for draft in [own_machine, followed] {
        let Err(CommandError::Invalid(why)) = draft.finish(&world, &mut history) else {
            panic!("a post that does not serve the machine must be refused");
        };
        assert!(why.contains(lathe) && why.contains("does not serve"), "{why}");
        assert_eq!(save_text(&world).expect("unchanged"), before);
    }
}

#[test]
fn guided_serving_post_is_accepted_and_lands_in_the_setup() {
    let (world, mut history) = legacy_world();
    let mill = posting::BUILTINS
        .iter()
        .map(|(n, _)| *n)
        .find(|n| posting::post_serves(n, camcraft_app::machine::Kind::Mill))
        .expect("a mill post ships");
    let draft = SetupGuideDraft {
        machine: Some(MachineSource::Builtin("VMC 3-axis")),
        post: Some(PostRef::Named(mill.into())),
        confirm_unassigned_operations: true,
        ..Default::default()
    };
    let name = draft.finish(&world, &mut history).expect("a serving post");
    let def = setup::def_of(&world, &name).expect("the new setup");
    assert_eq!(def.post, Some(PostRef::Named(mill.into())));
}

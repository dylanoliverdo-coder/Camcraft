//! #9459: a soft jaw is cut out of a casting in one setup, and it holds the part in
//! the next one. In the setup that cuts it the jaw is no fixture, and the casting is
//! raw stock only. So neither the strike check nor the gouge check reads the jaw,
//! and only the review note holds the post when the jaw changes under the program.
//! Provenance: the job of the issue, over the plate of the parent suite.
use super::version_places::{own_notes, turned, update};
use super::version_places_stock::{block, stock_from};
use super::*;
use camcraft_app::commands::turn_places::{LOOSE, VERSION};
use camcraft_app::commands::{ActivateSetup, CreateSetup, ImportFixture, MarkOperationReviewed, MoveFixture, SetStockSourceOnly, TagFixture};

const TOOL: &str = "EM-0400-2FL";
pub(super) const SHIFT: Location = Location { pos: Point3 { x: 5.0, y: 0.0, z: 0.0 }, rot: [0.0, 0.0, 0.0, 1.0] };
const HALF_TURN: Location = Location { pos: Point3 { x: 0.0, y: 0.0, z: 0.0 }, rot: [0.0, 0.0, 1.0, 0.0] };

fn import(world: &World, h: &mut History, name: &str, tris: Vec<Triangle>) {
    h.execute(world, ImportModel::from_mesh(name, Mesh::from_facets(tris)));
}

fn at(x: f64, tris: Vec<Triangle>) -> Vec<Triangle> {
    moved(tris, Point3::new(x, 0.0, 0.0), [0.0, 0.0, 0.0, 1.0])
}

/// The plate in a casting, and a Slot of Setup1 that cuts the casting. The post asks
/// for a model that it can judge: the next part, away from the job.
pub(super) fn casting() -> (World, History) {
    let (world, mut h) = document(Case::Baked, TOOL);
    import(&world, &mut h, "blank", block(100.0, 60.0, 20.0));
    import(&world, &mut h, "next part", at(300.0, block(10.0, 10.0, 10.0)));
    stock_from(&world, &mut h, "blank");
    h.execute(&world, CreateSetup::new(&world, None, None).expect("Setup2"));
    h.execute(&world, ActivateSetup::new(&world, Some("Setup1")).expect("activate"));
    let mut p = retype_params(&contour_params(), OpType::Slot as usize);
    let OpParams::Slot { a, b, width, top_z, bottom_z, .. } = &mut p else { panic!("expected Slot") };
    ((a.x, a.y), (b.x, b.y), *width) = ((-34.0, 0.0), (-26.0, 0.0), 6.0);
    // 3 mm into the plate, whose top is at Z5.
    (*top_z, *bottom_z) = (Height::fixed(10.0), Height::fixed(2.0));
    h.execute(&world, CreateOperation::new(&world, "Slot", TOOL, SrcRef::Stock, p).expect("slot"));
    h.execute(&world, SetStockSourceOnly::new(&world, true).expect("raw stock only"));
    (world, h)
}

pub(super) fn program(world: &World, h: &mut History) -> Result<String, String> {
    h.execute(world, GenerateOperation::new(world, "Slot").expect("the slot generates"));
    posting::post_setup_unwritten(world).map(|p| p.program).map_err(|e| e.to_string())
}

/// On `main` each of the three posted the old program, with no word.
#[test]
fn a_change_of_a_soft_jaw_holds_the_setup_that_cuts_it_out_of_a_casting() {
    for (what, note) in [("version", VERSION), ("move", LOOSE), ("turn", LOOSE)] {
        let (world, mut h) = casting();
        h.execute(&world, TagFixture::new(&world, "part", Some("Setup2")).expect("the jaw of Setup2"));
        // #10060: the slot cuts a casting with the jaw in it, so the tag asks one time.
        assert_eq!(own_notes(&world, "Slot"), [LOOSE], "{what}: the tag");
        h.execute(&world, MarkOperationReviewed::new(&world, "Slot").expect("review of the tag"));
        let before = program(&world, &mut h).expect("posts before");
        match what {
            "version" => update(&world, &mut h, "part", turned(180.0)),
            "move" => h.execute(&world, MoveFixture::new(&world, "part", SHIFT).expect("move")),
            _ => h.execute(&world, MoveFixture::new(&world, "part", HALF_TURN).expect("turn")),
        }
        assert_eq!(own_notes(&world, "Slot"), [note], "{what}");
        let why = program(&world, &mut h).expect_err("the slot can be at a wrong place");
        assert!(why.contains("Slot") && why.contains(note), "{what}: {why}");
        h.execute(&world, MarkOperationReviewed::new(&world, "Slot").expect("review"));
        assert_eq!(program(&world, &mut h).expect("posts after the review"), before, "{what}: the places stay");
        assert!(own_notes(&world, "Slot").is_empty(), "{what}: the review clears the note");
    }
}

/// The undo of the change removes the note.
#[test]
fn an_undo_of_the_change_of_the_jaw_ends_the_hold() {
    for version in [true, false] {
        let (world, mut h) = casting();
        h.execute(&world, TagFixture::new(&world, "part", Some("Setup2")).expect("the jaw of Setup2"));
        h.execute(&world, MarkOperationReviewed::new(&world, "Slot").expect("review of the tag"));
        if version {
            update(&world, &mut h, "part", turned(180.0));
        } else {
            h.execute(&world, MoveFixture::new(&world, "part", SHIFT).expect("move"));
        }
        assert_eq!(own_notes(&world, "Slot").len(), 1);
        assert!(h.undo(&world) && own_notes(&world, "Slot").is_empty(), "undo, version={version}");
        assert!(h.redo(&world) && own_notes(&world, "Slot").len() == 1, "redo, version={version}");
    }
}

/// The two jaws of an imported vise stand `gap` beside the casting. Its box
/// is round the casting, and its solids are not in it.
pub(super) fn vise(gap: f64, long: f64) -> Vec<Triangle> {
    let mut jaws = at(-60.0 - gap, block(20.0, long, 20.0));
    jaws.extend(at(60.0 + gap, block(20.0, long, 20.0)));
    jaws
}

#[test]
fn an_imported_vise_beside_a_casting_or_against_it_asks_nothing() {
    for gap in [0.0, 8.0] {
        let (world, mut h) = casting();
        let import = |tris| ImportModel::from_mesh("Vise", Mesh::from_facets(tris));
        h.execute(&world, ImportFixture::new(&world, import(vise(gap, 50.0)), None).expect("the vise"));
        update(&world, &mut h, "Vise", vise(gap, 40.0));
        assert!(own_notes(&world, "Slot").is_empty(), "gap {gap}: a new version");
        for (what, to) in [("move", Location { pos: Point3::new(0.0, 5.0, 0.0), ..SHIFT }), ("turn", HALF_TURN)] {
            h.execute(&world, MoveFixture::new(&world, "Vise", to).expect(what));
            assert!(own_notes(&world, "Slot").is_empty(), "gap {gap}: {what}");
        }
    }
}

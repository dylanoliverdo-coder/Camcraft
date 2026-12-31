//! #8281 with #8877: one step can turn the block under a fixture that stands
//! still, so an operation asks for a check, and take the anchored origin along.
//! The two parts belong to the same step, and each of them says one thing.
//! Provenance: the merger's order for #8327, over the parent suite.
use super::turn_fixture_tag::{TURNS, ends, entity, notes, op_of, posts, slot_on_a_jaw};
use super::*;
use camcraft_app::commands::turn_places::LOOSE;
use camcraft_app::commands::{ActivateSetup, CreateSetup, DeleteSetup, SetOperationSetup, SetSetupRelative, SetWcsOrigin};
use camcraft_app::geometry::IDENTITY_Q;
use camcraft_app::schema::{Operation, OperationMeta};
use camcraft_app::wcs_origin_watch::OriginWatch;
use camcraft_app::{setup, setup_relative, wcs_stock_anchor};

/// The corner of the jaw (X30..60, Y-10..10, top Z5) that the origin of Setup3
/// is anchored on, as a setup holds it that turns by 0, 90, 180 or 270 degrees.
const CORNER: [[f64; 3]; 4] = [[30.0, -10.0, 5.0], [-10.0, 30.0, 5.0], [-60.0, -10.0, 5.0], [-10.0, -60.0, 5.0]];

fn origin(world: &World) -> [f64; 3] {
    let p = model::transform_of(world, &setup::wcs_entity(world, Some("Setup3")).expect("WCS")).expect("placed").pos;
    [p.x, p.y, p.z]
}

fn at(got: [f64; 3], want: [f64; 3]) -> bool {
    got.iter().zip(want).all(|(a, b)| (a - b).abs() < 1e-6)
}

/// Each stock is made from the jaw, which has a tag. The Slot and the anchored
/// origin are in Setup3, and Setup2 holds the part turned by 90 degrees.
///
/// Each row: the step, how Setup3 holds the part before it, the angles of the
/// step, and the corner before and after it.
#[test]
fn a_step_that_asks_about_a_fixture_and_moves_an_origin_is_one_undo_step() {
    let still = [0.0; 3];
    let rows = [
        // The new link turns Setup3 (`AlignPartToSetup::linking`). Without the
        // link Setup3 has the hold of Setup2, and reads its own block.
        ("link", still, still, 0, 1),
        ("link", still, TURNS[1], 0, 3),
        // Nothing turns, and the link gives Setup3 the block of Setup1.
        ("link", TURNS[0], still, 0, 1),
        ("unlink", TURNS[0], still, 1, 0),
        ("turn", still, TURNS[1], 0, 2),
        // Setup3 stands behind Setup1 then, and takes its block.
        ("delete", TURNS[0], still, 0, 1),
    ];
    let mut bad = Vec::new();
    for (way, first, deg, from, to) in rows {
        let row = format!("{way} {first:?} {deg:?}");
        let (world, mut h) = slot_on_a_jaw(true, still, 0.0);
        h.execute(&world, CreateSetup::new(&world, None, None).expect("Setup3"));
        for name in ["Setup1", "Setup2", "Setup3"] {
            h.execute(&world, ActivateSetup::new(&world, Some(name)).expect("activate"));
            let shape = StockShape::FromModel { source: "jaw".into() };
            h.execute(&world, SetStock::new(&world, shape, Location::default()).expect("stock"));
        }
        h.execute(&world, SetWcsOrigin::on_stock_point(&world, Some("Setup3"), [0, 0, 2], IDENTITY_Q).expect("the corner"));
        h.execute(&world, AlignPartToSetup::angles(&world, "Setup2", TURNS[0]).expect("turn Setup2"));
        if first != still {
            h.execute(&world, AlignPartToSetup::angles(&world, "Setup3", first).expect("turn Setup3"));
        }
        if way == "unlink" {
            h.execute(&world, SetSetupRelative::link(&world, "Setup3", "Setup2", still).expect("link"));
        }
        let on_stock = Operation { src: SrcRef::Stock, ..op_of(&world, "Cut") };
        entity(&world, "Cut").entity_view(&world).set(on_stock);
        h.execute(&world, SetOperationSetup::new(&world, "Cut", Some("Setup3")).expect("Setup3"));
        entity(&world, "Cut").entity_view(&world).set(OperationMeta::default());
        let state = || (origin(&world), notes(&world, "Cut"), setup::names(&world), setup_relative::relative_to(&world, "Setup3"), setup_align::stored(&world, "Setup3"));
        let (before, places, steps) = (state(), ends(&op_of(&world, "Cut")), h.done_len());
        let watch = OriginWatch::take(&world);
        match way {
            "link" => h.execute(&world, SetSetupRelative::link(&world, "Setup3", "Setup2", deg).expect("link")),
            "unlink" => h.execute(&world, SetSetupRelative::unlink(&world, "Setup3").expect("unlink")),
            "delete" => h.execute(&world, DeleteSetup::new(&world, "Setup2").expect("an empty setup")),
            _ => h.execute(&world, AlignPartToSetup::angles(&world, "Setup3", deg).expect("turn Setup3")),
        }
        let (after, told) = (state(), watch.notes(&world));
        let word = wcs_stock_anchor::posted_word(&world, &setup::wcs_entity_name(&world, Some("Setup3")));
        let moved = at(before.0, CORNER[from]) && at(after.0, CORNER[to]);
        let named = after.1 == [LOOSE] && told.len() == 1 && told[0].starts_with(&format!("{word} moved with the stock"));
        let one = h.done_len() == steps + 1 && h.undo(&world) && state() == before && watch.notes(&world).is_empty();
        let again = h.redo(&world) && state() == after && watch.notes(&world) == told;
        let held = posts(&world, &mut h).is_err() && ends(&op_of(&world, "Cut")) == places;
        if !(moved && named && one && again && held) {
            bad.push(format!("{row}: moved={moved} named={named} undo={one} redo={again} held={held}\n  {before:?}\n  {after:?}\n  {told:?}"));
        }
    }
    assert!(bad.is_empty(), "{} rows:\n{}", bad.len(), bad.join("\n"));
}

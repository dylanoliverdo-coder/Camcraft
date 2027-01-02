//! A piece at a vise with an imported shape: the old sizes of the vise make no bed (#10164).
//! Provenance: our own fixtures over plain vise practice.

use super::*;

/// The real shape of the second vise in its own frame: a body from Y-130 to `end`, with its top
/// at `top`.
fn other_body(end: f64, top: f64) -> Mesh {
    box_of([-62.5, -130.0, -69.0], [62.5, end, top])
}

/// A vise with an imported shape has no known bed. A piece whose shape is in the old bed is held
/// where it is in the real steel, and it posts where the real shape ends before it. The sizes of the
/// block are on the floor.
#[test]
fn the_old_bed_of_an_imported_vise_is_no_steel() {
    for plain in [true, false] {
        for (end, held) in [(130.0, true), (11.0, false)] {
            let case = format!("a plain fixture {plain}, the vise ends at Y{end}");
            let mut j = two_vises(CENTRED, at(SECOND, 0.0, 0.0));
            // From Y12 to Y22, and 5 mm in the old bed.
            let name = if plain { j.file("Stop", box_of([65.5, 12.0, -5.0], [85.5, 22.0, 2.0])) } else { j.block([20.0, 10.0, 7.0], at(75.5, 17.0, 0.0)) };
            if !plain {
                j.import_over(&name, box_of([-10.0, -5.0, -5.0], [10.0, 5.0, 2.0]));
            }
            let vise = j.vise.clone();
            j.import_over(&vise, other_body(end, 0.0));
            let noun = if plain { "fixture" } else { "block" };
            let text = format!("the {noun} '{name}' stands in the steel of the vise, which has an imported shape");
            j.answers(&vise, AWAY, held.then_some(text.as_str()), &case);
        }
    }
}

/// A soft jaw belongs in the vise, and nobody knows the jaws of an imported one: it is said and
/// not held. The same for a fixture on the old floor, where the real one is 2 mm higher. Clear of
/// the real steel nothing is said.
#[test]
fn steel_in_an_imported_vise_away_from_its_old_bed_is_said() {
    for (plain, top, said) in [(false, 0.0, true), (false, -10.0, false), (true, 2.0, true), (true, 0.0, false)] {
        let mut j = two_vises(CENTRED, at(SECOND, 0.0, 0.0));
        let (what, _, mut place, _) = pieces()[2].clone();
        place.pos.z = -5.0;
        let name = if plain { j.file("Stop", box_of([65.5, 12.0, 0.0], [85.5, 22.0, 7.0])) } else { j.insert(&what, place) };
        let vise = j.vise.clone();
        j.import_over(&vise, other_body(130.0, top));
        assert!(j.holds().is_empty(), "{top}: {:?}", j.holds());
        let words = format!("it is drawn in the steel of the vise '{vise}', which has an imported shape");
        let found = j.found();
        assert_eq!(found.iter().any(|f| f.fixture == name && f.level == Level::Unchecked && f.what.contains(&words)), said, "{top}: {found:?}");
    }
}

/// An open mesh round the edge of the vise has no inside to compare, and no face of it is in the
/// steel: the post says that nothing checked the two.
#[test]
fn an_open_mesh_at_an_imported_vise_is_said() {
    let mut j = two_vises(CENTRED, at(SECOND, 0.0, 0.0));
    // The vise ends at X191. The far side at X200 is missing.
    let hook = joined(&[box_of([195.0, -5.0, -20.0], [200.0, 5.0, 7.0]), box_of([180.0, -5.0, 1.0], [200.0, 5.0, 7.0])]);
    let open = hook.facets.iter().filter(|t| [t.a, t.b, t.c].iter().any(|q| q.x < 199.0)).copied().collect::<Vec<_>>();
    let name = j.file("Stop", Mesh::from_facets(open));
    let vise = j.vise.clone();
    j.import_over(&vise, other_body(130.0, 0.0));
    let words = format!("it stands at the vise '{vise}', and '{vise}' has an imported shape: nothing checked");
    let found = j.found();
    assert!(j.holds().is_empty() && found.iter().any(|f| f.fixture == name && f.what.contains(&words)), "{found:?}");
}

/// `main` holds a block by its old size in a jaw, also of a vise with an imported shape. It is in the
/// real steel too, 2 mm over the old floor: the hold names the block, and no warning says it again.
#[test]
fn a_hold_that_names_the_piece_has_no_warning_beside_it() {
    for (y, held) in [(27.0, true), (17.0, false)] {
        let mut j = two_vises(CENTRED, at(SECOND, 0.0, 0.0));
        let name = j.block([20.0, 10.0, 7.0], at(75.5, y, 0.0));
        let vise = j.vise.clone();
        j.import_over(&vise, other_body(130.0, 2.0));
        let holds = j.holds();
        assert_eq!(holds.iter().any(|f| f.fixture == vise && f.what.contains(&name) && f.what.contains("in a jaw")), held, "Y{y}: {holds:?}");
        let found = j.found();
        assert_eq!(found.iter().any(|f| f.fixture == name && f.level == Level::Unchecked), !held, "Y{y}: {found:?}");
    }
}

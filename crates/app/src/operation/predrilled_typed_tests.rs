//! #1449: the typed pre-drilled entry point, unit by unit - the door, the
//! width, the region and the depth each refuse by name, and a hole that
//! passes joins the proved holes with its own note. Our own fixtures.

use super::{TYPED_HOLE_POSED, deep_enough, with_typed};
use crate::cl::{Move, MoveKind, Toolpath};
use crate::geo2d::{Loop, Point2, Region};
use crate::geometry::Point3;
use crate::links::{Approach, TypedHole};
use crate::machining2d::PreHole;
use crate::operation::predrilled_entry::proved_holes;

fn hole() -> TypedHole {
    TypedHole { x: 1.0, y: 2.0, diameter: 4.2, bottom_z: 12.0, exists: true }
}

fn approach(h: TypedHole) -> Approach {
    Approach { predrilled: true, typed_hole: Some(h), ..Approach::DEFAULT }
}

/// The square of half width 10 about the origin.
fn square() -> Region {
    let p = |x: f64, y: f64| Point2::new(x, y);
    let pts = vec![p(-10.0, -10.0), p(10.0, -10.0), p(10.0, 10.0), p(-10.0, 10.0)];
    match Loop::new(pts).and_then(|l| Region::new(vec![l])) {
        Ok(r) => r,
        Err(e) => panic!("region: {e:?}"),
    }
}

fn run(h: TypedHole, posed: bool) -> Result<(Vec<PreHole>, Vec<String>), String> {
    // No drill ahead: the proof gives no hole and its "no drill" note.
    let (holes, notes) = proved_holes(&[], 2.0, None, posed);
    with_typed(holes, notes, &approach(h), 4.0, &square(), posed, None)
}

#[test]
fn a_typed_hole_with_the_choice_joins_the_holes_and_says_whose_word_it_is() {
    let (holes, notes) = run(hole(), false).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(holes, vec![PreHole { at: Point2::new(1.0, 2.0), floor: 12.0 }]);
    assert_eq!(notes.len(), 1, "the \"no drilling operation ahead\" note is left out: {notes:?}");
    assert!(notes[0].contains("the typed entry point at (1.000, 2.000) - 4.200 mm across, open to Z 12.000"), "{notes:?}");
    assert!(notes[0].contains("rides the user's choice \"the hole exists\"; no drilling operation ahead proves it"), "{notes:?}");
}

#[test]
fn without_the_choice_the_generator_refuses_too() {
    let why = run(TypedHole { exists: false, ..hole() }, false).err().unwrap_or_default();
    assert!(why.contains("has no drilling operation behind it"), "{why}");
}

#[test]
fn a_hole_too_narrow_outside_or_posed_refuses_the_operation() {
    let why = run(TypedHole { diameter: 4.1, ..hole() }, false).err().unwrap_or_default();
    assert!(why.contains("is 4.100 mm across - under the 4.200 mm the 4.000 mm tool needs"), "{why}");
    let why = run(TypedHole { x: 10.5, ..hole() }, false).err().unwrap_or_default();
    assert!(why.contains("(10.500, 2.000) lies outside the region this pocket cuts"), "{why}");
    assert_eq!(run(hole(), true).err().as_deref(), Some(TYPED_HOLE_POSED));
}

#[test]
fn with_pre_drilled_entry_off_or_no_point_nothing_changes() {
    let off = Approach { predrilled: false, ..approach(TypedHole { exists: false, ..hole() }) };
    let kept = vec!["entry: a note".to_string()];
    assert_eq!(with_typed(vec![], kept.clone(), &off, 4.0, &square(), false, None), Ok((vec![], kept.clone())));
    let none = Approach { predrilled: true, ..Approach::DEFAULT };
    assert_eq!(with_typed(vec![], kept.clone(), &none, 4.0, &square(), true, None), Ok((vec![], kept)));
    assert_eq!(deep_enough(&none, &Toolpath::default()), Ok(()));
}

#[test]
fn a_hole_that_ends_above_the_deepest_cut_refuses_with_both_heights() {
    let mv = |kind, z0: f64, z1: f64| Move {
        rotary: None,
        kind,
        from: Point3::new(0.0, 0.0, z0),
        to: Point3::new(0.0, 0.0, z1),
        feed: Some(100.0),
        arc: None,
        axis: None,
    };
    let path = Toolpath {
        // A rapid below the cut is not a cut: only the feed to Z 8 counts.
        moves: vec![mv(MoveKind::Rapid, 30.0, 5.0), mv(MoveKind::Feed, 20.0, 8.0)],
        ..Toolpath::default()
    };
    let why = deep_enough(&approach(hole()), &path).err().unwrap_or_default();
    assert!(why.contains("is open only to Z 12.000 - above the deepest cut at Z 8.000"), "{why}");
    assert_eq!(deep_enough(&approach(TypedHole { bottom_z: 8.0, ..hole() }), &path), Ok(()));
    assert_eq!(deep_enough(&approach(hole()), &Toolpath::default()), Ok(()), "no cut, nothing to refuse");
}

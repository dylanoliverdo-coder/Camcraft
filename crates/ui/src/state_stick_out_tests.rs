//! The stick-out as a function of what was typed, what is stored and the
//! length in the form; each number is worked out by hand.
//! Gate map: covers ui::state.
//! Provenance: our own tests over our own rule.

use super::*;

fn stored(stick_out: f64, length: f64) -> Option<Stored> {
    Some(Stored { stick_out, length, same_holder: true })
}

#[test]
fn the_stick_out_follows_stays_or_goes_down() {
    let other = |stick_out, length| Some(Stored { stick_out, length, same_holder: false });
    for (what, typed, stored, length, want) in [
        ("equal to the length: follows, shorter", None, stored(55.0, 55.0), 35.0, 35.0),
        ("equal to the length: follows, longer", None, stored(55.0, 55.0), 65.0, 65.0),
        ("measured before: stays when the tool gets longer", None, stored(50.0, 55.0), 80.0, 50.0),
        ("measured before: stays while it fits", None, stored(50.0, 55.0), 52.0, 50.0),
        ("measured before: goes down to a shorter tool", None, stored(50.0, 55.0), 35.0, 35.0),
        ("an old document that has it too long: a look changes nothing", None, stored(55.0, 35.0), 35.0, 55.0),
        ("and the next length sets it right", None, stored(55.0, 35.0), 40.0, 40.0),
        ("typed in this edit: stays", Some((50.0, 55.0)), stored(55.0, 55.0), 80.0, 50.0),
        ("typed in this edit, equal to the length: his number", Some((55.0, 55.0)), stored(50.0, 55.0), 80.0, 55.0),
        ("typed too long: shown as typed, and refused", Some((60.0, 55.0)), stored(55.0, 55.0), 55.0, 60.0),
        ("typed, then the tool gets shorter", Some((50.0, 55.0)), stored(55.0, 55.0), 35.0, 35.0),
        ("typed, shorter and back", Some((50.0, 55.0)), stored(55.0, 55.0), 55.0, 50.0),
        ("a first holder takes the length in the form", None, None, 35.0, 35.0),
        ("another holder keeps a measured stick-out", None, other(50.0, 55.0), 55.0, 50.0),
        ("another holder follows as the old one did", None, other(55.0, 55.0), 35.0, 35.0),
        ("another holder never takes one that is too long", None, other(55.0, 35.0), 35.0, 35.0),
    ] {
        assert_eq!(worked_out(typed, stored, length), want, "{what}");
    }
}

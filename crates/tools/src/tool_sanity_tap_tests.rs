//! #9464: a tap whose pitch is not set, by the three readings of the law.
//! Provenance: our own tests over our own law.

use super::*;
use crate::tools::catalog;

/// #9464: a tap is held the same way, and only for a pitch of 0.
#[test]
fn a_tap_with_the_pitch_not_set_is_held_and_never_sane() {
    let (_, base) = catalog().into_iter().find(|(_, t)| t.kind == ToolKind::Tap).expect("a tap");
    let tap = Tool { pitch: 0.0, ..base };
    assert_eq!(tap.why_not_sane().as_deref(), Some("a tap's thread pitch 0 mm must be over 0"));
    assert_eq!(tap.why_not_sane_with_the_pitch_unknown(), None);
    assert_eq!(tap.why_not_sane_for_project_load(), None);
    for pitch in [-1.0, f64::NAN] {
        let bad = Tool { pitch, ..tap.clone() };
        assert!(bad.why_not_sane_with_the_pitch_unknown().is_some(), "{pitch}");
        assert!(bad.why_not_sane_for_project_load().is_some(), "{pitch}");
    }
}

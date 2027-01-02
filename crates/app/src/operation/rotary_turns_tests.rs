//! Pins of [`super::of`] (#7667): which words the rotary verify reads on
//! the shipped machines and on the tilt head with its nest turned over.
//! Our own machine files; no vendor material.

use super::*;

fn shipped(text: &str) -> Machine {
    crate::machine::parse_mch(text).expect("a shipped machine")
}

const TILT_HEAD: &str = include_str!("../../../../assets/machines/tilthead.mch");

#[test]
fn a_machine_with_one_a_rotary_reads_one_angle_about_x() {
    for text in [
        include_str!("../../../../assets/machines/tormach-770mx-microarc4.mch"),
        include_str!("../../../../assets/machines/tormach-770mx-microarc4-right.mch"),
        include_str!("../../../../assets/machines/haas-vf2-hrt210.mch"),
        include_str!("../../../../assets/machines/linuxcnc-4axis.mch"),
    ] {
        let m = shipped(text);
        assert_eq!(of(Some(&m)), RotaryTurns::LoneA, "{}", m.model);
    }
}

#[test]
fn a_pair_of_a_stated_nest_reads_the_solved_joints() {
    let mut m = shipped(TILT_HEAD);
    assert!(matches!(of(Some(&m)), RotaryTurns::AOuter(_)), "A carries B");
    // The nest turned over: B carries A.
    for a in m.axes.iter_mut().filter(|a| a.rotary) {
        a.parent = (a.name == "A").then(|| "B".to_owned());
    }
    assert!(matches!(of(Some(&m)), RotaryTurns::BOuter(_)), "B carries A");
    let table = shipped(include_str!("../../../../assets/machines/horizontal-ab-5axis-g550style.mch"));
    assert!(matches!(of(Some(&table)), RotaryTurns::BOuter(_)), "a table B on A");
    // A nest that the file does not state.
    for a in m.axes.iter_mut().filter(|a| a.rotary) {
        a.parent = None;
    }
    assert_eq!(of(Some(&m)), RotaryTurns::Letters, "not stated");
}

#[test]
fn a_chain_that_is_not_known_keeps_the_letters() {
    assert_eq!(of(None), RotaryTurns::Letters, "no machine");
    let ac = shipped(include_str!("../../../../assets/machines/ac-trunnion-mach4.mch"));
    assert_eq!(of(Some(&ac)), RotaryTurns::Letters, "an A and a C");
    // One rotary, but its line is not stated.
    let mut m = shipped(include_str!("../../../../assets/machines/tormach-770mx-microarc4.mch"));
    m.axes.iter_mut().filter(|a| a.rotary).for_each(|a| a.axis = None);
    assert_eq!(of(Some(&m)), RotaryTurns::Letters, "no stated line");
}

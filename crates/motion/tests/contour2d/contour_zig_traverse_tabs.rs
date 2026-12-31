//! #8647 pins, continued from `contour_zig_traverse_rings`: a tabbed level
//! below a zig-zag of the path's first engagement rises over the core, and
//! so does a tabbed level where a chord took one of the levels above.
//!
//! Gate map (#8647): covers camcraft_motion::machining2d
//! (contour_step, start_plane, contour_params).
//! Provenance: our own height-grid reading of the path; no vendor material.

use camcraft_motion::cl::{Move, MoveKind};
use camcraft_motion::entry::Entry3D;
use camcraft_motion::geo2d::Region;
use camcraft_motion::links::Link;
use camcraft_motion::machining2d::{Lead, contour};

use super::contour_zig_traverse_carried::{Case, RAPID_SLACK, per_move, square};

const RETRACT: f64 = 11.0;
const MATERIAL: f64 = 16.0;
const CLEARANCE: f64 = 22.0;
const PLUNGE_HEIGHT: f64 = 1.0;

/// Top at Z 10, two levels of 2 mm, and carried stock 5 mm over the retract
/// plane; Retract links, Ramp transition.
fn case(entry: Entry3D, tabs: bool, pass: Link) -> Case {
    Case {
        tool: 6.0,
        top: 10.0,
        step: 2.0,
        depth: 4.0,
        material: MATERIAL,
        retract: RETRACT,
        clearance: CLEARANCE,
        entry,
        ramp_angle: 10.0,
        ramp_max_len: 0.0,
        plunge_height: PLUNGE_HEIGHT,
        overlap: 0.0,
        lead: Lead::Arc { radius: 2.0 },
        tabs,
        stock_to_leave: 0.0,
        helix_radius: 2.0,
        pass,
    }
}

/// One bore and two levels, tabs on the lower one: the Ramp entry's
/// zig-zag comes down from clearance, so its own traverse does not rise,
/// but the core still stands at the carried top when the tabbed level
/// crosses to its dive (at the retract plane before #8840).
#[test]
fn a_tabbed_level_below_the_first_engagement_rises_over_the_core() {
    for transition in [Entry3D::Ramp, Entry3D::Helix, Entry3D::Plunge] {
        let c = case(Entry3D::Ramp, true, Link::Clearance);
        let mut p = c.params();
        p.links.transition = Some(transition);
        // The tabs are as high as the step: no level stands between the two.
        p.tab_height = c.step;
        let tp = contour(&square(15.0), &p).expect("the contour posts");
        let deep = per_move(&tp, c.tool / 2.0, 20.0, MATERIAL);
        let level = tp.moves.iter().position(|m| m.kind != MoveKind::Rapid && m.to.z < c.top - c.step - 1e-9).expect("the tabbed level");
        let cut = tp.moves.iter().position(|m| m.kind != MoveKind::Rapid).expect("a cut");
        for i in (cut..level).filter(|&i| tp.moves[i].kind == MoveKind::Rapid) {
            assert!(deep[i] <= RAPID_SLACK, "{transition:?}: move {i} meets {:.3} mm of carried stock: {:?}", deep[i], tp.moves[i]);
        }
        let rises = tp.moves.iter().filter(|m| m.kind == MoveKind::Rapid && (m.from.z - m.to.z).abs() < 1e-9 && (m.to.z - MATERIAL - PLUNGE_HEIGHT).abs() < 1e-9).count();
        assert!(rises > 0, "{transition:?}: the tabbed level crosses at the carried top plus the plunge height");
    }
}

/// The Z of the traverse to the dive of the last level, which is tabbed.
fn last_crossing(c: &Case, tab_height: f64, region: &Region) -> f64 {
    let mut p = c.params();
    (p.tab_count, p.tab_height) = (3, tab_height);
    let tp = contour(region, &p).expect("the contour posts");
    let level = tp.moves.iter().position(|m| m.kind != MoveKind::Rapid && m.to.z < p.bottom_z + 1e-9).expect("the tabbed level");
    let across = |m: &&Move| m.kind == MoveKind::Rapid && (m.to.x - m.from.x).hypot(m.to.y - m.from.y) > 1e-6;
    tp.moves[..level].iter().rev().find(across).expect("the traverse to its dive").to.z
}

/// Two seeded cases: a square bore, Plunge entry, Ramp transition, four
/// levels, the last one tabbed.
/// - The second level zig-zags and the chord takes the third. The chord
///   cuts only its own line: the core beside it still stands.
/// - The chord takes the second level and the third zig-zags, in a column
///   that is open to the level above.
#[test]
fn a_tabbed_level_rises_after_a_lower_zig_zag_beside_a_chord() {
    let zig_then_chord = Case {
        top: 0.0,
        step: 2.7356003689916584,
        depth: 8.206801106974975,
        material: 7.174781344390908,
        retract: 1.2742584385139906,
        clearance: 12.174781344390908,
        ramp_angle: 11.333941032792941,
        plunge_height: 0.0,
        lead: Lead::Linear { length: 3.803462226280642 },
        ..case(Entry3D::Plunge, true, Link::Clearance)
    };
    let chord_then_zig = Case {
        tool: 4.0,
        top: 0.0,
        step: 3.238530515684748,
        depth: 9.715591547054245,
        material: 7.799469540701365,
        retract: 0.6986634239729992,
        clearance: 12.799469540701365,
        ramp_angle: 25.323226447399854,
        overlap: 2.8044060990904995,
        lead: Lead::Arc { radius: 1.6143234202733567 },
        ..case(Entry3D::Plunge, true, Link::Clearance)
    };
    for (what, c, tabs, h) in [
        ("a zig-zag, then a chord", zig_then_chord, 1.8414842774879883, 17.224173),
        ("a chord, then a zig-zag", chord_then_zig, 2.0367074849413482, 20.919216),
    ] {
        let z = last_crossing(&c, tabs, &square(h));
        assert!((z - c.material - c.plunge_height).abs() < 1e-9, "{what}: the tabbed level crosses at Z {z:.4}, not over the core");
    }
}

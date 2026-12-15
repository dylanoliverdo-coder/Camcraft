//! Unit pins for the `pass_link` arm of #5784 (review of #6200): a second
//! pass of one level whose start is in uncut stock, with no certified area
//! (`links_cert == None`). A centre-cutting tool's dive there is named and
//! marked; a tool that is not centre-cutting is refused by name. The public
//! generators reach this arm only through the level descent first, so the
//! levels here are hand-built.
//!
//! Provenance: our own fixtures.

use super::super::levels::{Motion, run_level_walks};
use crate::approach::CENTER_CUT_REFUSAL;
use crate::cl::{PathBuilder, Toolpath};
use crate::entry::Entry3D;
use crate::geo2d::Point2;
use crate::geometry::Point3;
use crate::links::{Approach, Links};

/// Two passes 30 mm apart on one level at Z -3 under a stock top at Z 0,
/// with a 10 mm tool and no certified area.
fn two_passes(entry: Entry3D, center_cutting: bool) -> Toolpath {
    let links = Links { approach: Approach { center_cutting, ..Approach::DEFAULT }, ..Links::PLANAR };
    let m = Motion::new(5.0, None, 500.0, 100.0)
        .with_entry(entry, 1.0)
        .with_arc_radius(10.0)
        .with_links(links, 1.0)
        .with_top(0.0);
    let passes = vec![
        vec![Point2::new(0.0, 0.0), Point2::new(20.0, 0.0)],
        vec![Point2::new(0.0, 30.0), Point2::new(20.0, 30.0)],
    ];
    let mut b = PathBuilder::approached(Point3::new(0.0, 0.0, 5.0));
    run_level_walks(&mut b, &passes, &[-3.0], &m, None, None, None);
    b.finish()
}

/// The notes that name the no-room dive at the second pass start.
fn second_start_dives(t: &Toolpath) -> usize {
    t.notes
        .iter()
        .filter(|n| n.contains("(0.000, 30.000)") && n.contains("no certified room for the selected entry"))
        .count()
}

#[test]
fn a_centre_cutting_dive_at_an_uncertified_pass_start_is_named_and_marked() {
    for entry in [Entry3D::Ramp, Entry3D::Helix] {
        let t = two_passes(entry, true);
        assert_eq!(second_start_dives(&t), 1, "{entry:?}: the pass-start dive is named: {:?}", t.notes);
        assert!(
            t.notes.iter().any(|n| n == super::super::STAND_IN_DIVE_NOTE),
            "{entry:?}: marked for the stand-in dive warning: {:?}",
            t.notes
        );
        assert!(
            !t.notes.iter().any(|n| n.starts_with(CENTER_CUT_REFUSAL)),
            "{entry:?}: a centre-cutting tool is not refused: {:?}",
            t.notes
        );
    }
}

#[test]
fn a_selected_plunge_at_an_uncertified_pass_start_is_not_a_stand_in() {
    let t = two_passes(Entry3D::Plunge, true);
    assert_eq!(second_start_dives(&t), 0, "a selected Plunge is the asked entry: {:?}", t.notes);
    assert!(!t.notes.iter().any(|n| n == super::super::STAND_IN_DIVE_NOTE), "{:?}", t.notes);
}

#[test]
fn a_tool_that_is_not_centre_cutting_is_refused_at_an_uncertified_pass_start() {
    let t = two_passes(Entry3D::Ramp, false);
    assert!(
        t.notes.iter().any(|n| n.starts_with(CENTER_CUT_REFUSAL)
            && n.contains("the dive at the pass start (0.000, 30.000) has no certified room")),
        "the pass-start dive is refused by name: {:?}",
        t.notes
    );
    assert!(crate::approach::refusal(&t).is_some(), "the refusal reaches the op: {:?}", t.notes);
}

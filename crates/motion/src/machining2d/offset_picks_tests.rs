//! #3325: `held` measures an entry where it begins, and excuses only an
//! entry that is on the record of the posted air entries (`AirMeet`). The
//! moves of the fixture - a plunge far from the pick, a flat lead, then a
//! flat arc - are the shape of an air entry and of a dive that stands in
//! for a blocked Arc: without the record they are refused, whatever entry
//! was asked.

use super::*;
use crate::cl::{Move, MoveKind};
use crate::entry::Entry3D;
use crate::geometry::Point3;
use crate::machining2d::{Links, PocketStrategy};
use crate::path_picks::{PathPick, PathPicks};

/// One vertical plunge at (60, 60), one flat lead onto (10, 10), one flat
/// arc to (12, 12). The start pick at (11, 10) is within the reach of the
/// ring and far from the plunge.
fn far_entry_path() -> Toolpath {
    let plunge = Move::new(MoveKind::Plunge, Point3::new(60.0, 60.0, 10.0), Point3::new(60.0, 60.0, 0.0), None);
    let lead = Move::new(MoveKind::Feed, Point3::new(60.0, 60.0, 0.0), Point3::new(10.0, 10.0, 0.0), Some(600.0));
    let arc = Move::new(MoveKind::Feed, Point3::new(10.0, 10.0, 0.0), Point3::new(12.0, 12.0, 0.0), Some(600.0))
        .with_arc(Point2::new(10.0, 12.0), true);
    Toolpath::new(vec![plunge, lead, arc])
}

fn pocket(entry: Entry3D) -> PocketParams {
    // One level at Z 0: the path's plane.
    PocketParams {
        tool_diameter: 6.0,
        stepover: 2.0,
        stock_to_leave: 0.0,
        clearance_z: 10.0,
        top_z: 0.0,
        bottom_z: 0.0,
        stepdown: 2.0,
        feed: 600.0,
        plunge_feed: 200.0,
        climb: true,
        strategy: PocketStrategy::Waterline,
        retract_z: None,
        entry,
        helix_radius: 1.5,
        optimal_load: 0.1,
        blend_turns: false,
        blend_radius: None,
        links: Links::PLANAR,
    }
}

fn seam(kind: &'static str) -> LevelSeam {
    let start = vec![PathPick::xy(Point2::new(11.0, 10.0))];
    LevelSeam::of(&PathPicks { start, exit: vec![], tabs: vec![] }).with_kind(kind)
}

fn why(entry: Entry3D, meets: &[AirMeet]) -> Option<String> {
    held(&far_entry_path(), &pocket(entry), &seam("2D Pocket"), meets).err().map(|e| e.to_string())
}

#[test]
fn a_far_entry_is_refused_unless_it_is_on_the_air_entry_record() {
    for entry in [Entry3D::Plunge, Entry3D::Helix, Entry3D::Ramp, Entry3D::Arc] {
        let e = why(entry, &[]);
        assert!(e.as_deref().is_some_and(|w| w.contains("start point") && w.contains("(60.000, 60.000)")), "{entry:?}: {e:?}");
    }
    let posted = AirMeet { z: 0.0, plunge: Point2::new(60.0, 60.0), meet: Point2::new(12.0, 12.0) };
    assert_eq!(why(Entry3D::Arc, &[posted]), None, "the posted air entry holds the pick where its arc meets the ring");
    for (what, other) in [
        ("another level", AirMeet { z: -2.0, ..posted }),
        ("another plunge", AirMeet { plunge: Point2::new(60.0, 50.0), ..posted }),
        ("a join far from the pick", AirMeet { meet: Point2::new(40.0, 12.0), ..posted }),
    ] {
        assert!(why(Entry3D::Arc, &[other]).is_some(), "{what} excuses nothing");
    }
}

#[test]
fn a_seam_without_a_kind_still_reads_as_a_sentence() {
    let mut ring = vec![vec![Point2::new(80.0, 0.0), Point2::new(90.0, 0.0), Point2::new(90.0, 9.0), Point2::new(80.0, 0.0)]];
    let e = seat(&seam(""), &mut ring, 0.0, 6.0, false).err().map(|e| e.to_string());
    assert!(e.as_deref().is_some_and(|w| w.contains("first ring of the operation at Z")), "{e:?}");
}

//! Unit tests for hole classification and grouping by diameter and type (#6131).

use super::{classify_hole, group_holes, Hole, HoleType};
use crate::geo2d::Point2;

fn hole(x: f64, y: f64, dia: f64, through: bool, stepped: bool) -> Hole {
    Hole {
        xy: Point2::new(x, y),
        radius: dia * 0.5,
        entry_z: 10.0,
        floor_z: if through { 0.0 } else { 4.0 },
        through,
        stepped,
    }
}

#[test]
fn classifies_through_blind_counterbored_and_tapped_holes() {
    assert_eq!(classify_hole(&hole(0.0, 0.0, 6.0, true, false), &[]), HoleType::Through);
    assert_eq!(classify_hole(&hole(0.0, 0.0, 6.0, false, false), &[]), HoleType::Blind);
    assert_eq!(classify_hole(&hole(0.0, 0.0, 6.6, true, true), &[]), HoleType::Counterbored);
    assert_eq!(classify_hole(&hole(0.0, 0.0, 6.6, false, true), &[]), HoleType::Counterbored);
    // Distinctive metric tap-drill (M8: 6.8 mm) and ISO 724 minor (M6: 4.917 mm)
    assert_eq!(classify_hole(&hole(0.0, 0.0, 6.8, true, false), &[]), HoleType::Tapped);
    assert_eq!(classify_hole(&hole(0.0, 0.0, 4.917, false, false), &[]), HoleType::Tapped);
    // Whole-mm Ø5.0 mm stays through without a matching tap tool, and becomes tapped with M6 tap
    assert_eq!(classify_hole(&hole(0.0, 0.0, 5.0, true, false), &[]), HoleType::Through);
    assert_eq!(classify_hole(&hole(0.0, 0.0, 5.0, true, false), &[5.0, 4.917]), HoleType::Tapped);
}

#[test]
fn groups_same_diameter_by_hole_type_and_separates_diameters() {
    let holes = vec![
        hole(10.0, 10.0, 6.6, true, false),  // through Ø6.6
        hole(20.0, 10.0, 6.6, true, true),   // counterbored Ø6.6
        hole(30.0, 10.0, 6.61, true, false), // within 0.05 mm of Ø6.6 through
        hole(40.0, 10.0, 6.8, true, false),  // tapped Ø6.8
        hole(50.0, 10.0, 4.0, false, false), // blind Ø4.0
    ];
    let groups = group_holes(&holes, &[]);
    assert_eq!(groups.len(), 4, "{groups:?}");
    assert_eq!((groups[0].hole_type, groups[0].holes.len()), (HoleType::Blind, 1));
    assert!((groups[0].diameter - 4.0).abs() < 1e-6);
    assert_eq!((groups[1].hole_type, groups[1].holes.len()), (HoleType::Through, 2));
    assert!((groups[1].diameter - 6.6).abs() < 0.05);
    assert_eq!((groups[2].hole_type, groups[2].holes.len()), (HoleType::Counterbored, 1));
    assert!((groups[2].diameter - 6.6).abs() < 0.05);
    assert_eq!((groups[3].hole_type, groups[3].holes.len()), (HoleType::Tapped, 1));
    assert!((groups[3].diameter - 6.8).abs() < 0.05);
}

#[test]
fn ignores_degenerate_holes_without_panicking() {
    let bad = Hole {
        xy: Point2::new(f64::NAN, 0.0),
        radius: 3.0,
        entry_z: 10.0,
        floor_z: 0.0,
        through: true,
        stepped: false,
    };
    assert!(group_holes(&[bad], &[f64::NAN, -1.0]).is_empty());
}

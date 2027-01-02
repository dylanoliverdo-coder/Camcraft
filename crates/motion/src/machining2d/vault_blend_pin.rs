//! One pin for the two laws of `ladder_lift::push_lifted` (#9219, #9269).
//! The vault ring's posted opening bite stays within one stepdown, and the
//! pocket's new straight feed through blend rest is named. The bite is stock
//! that still stands, read 0.05 mm inside the tool radius. A single move's Z
//! drop is not this law: a helix's segments are short either way.
//!
//! Split from `circular_tests.rs` for the 400-line law. Provenance: that
//! file's vault fixture, and the blend pocket of `pocket_blend_level`. No
//! vendor material.

use super::super::super::blend_rest::BLEND_REST_FEED;
use super::super::super::pocket::{PocketParams, PocketStrategy, pocket};
use super::super::{CircularParams, PassStart, circular};
use super::posted_opening_bite;
use crate::entry::Entry3D;
use crate::geo2d::{Loop, Point2, Region};
use crate::links::{Link, Links};

#[test]
fn a_vault_ring_and_a_named_blend_feed() {
    let mut links = Links::PLANAR;
    links.approach.plunge_height = 5.0;
    let stepdown = 2.0;
    let vault = CircularParams {
        center: Point2::new(0.0, 0.0),
        radius: 20.0,
        bottom_z: 8.0,
        top_z: 20.0,
        tool_diameter: 10.0,
        stock_to_leave: 0.0,
        stepover: 4.0,
        stepdown,
        clearance_z: 30.0,
        retract_z: None,
        feed: 800.0,
        plunge_feed: 200.0,
        climb: true,
        vault: true,
        pass_start: PassStart::Auto,
        entry: Entry3D::Helix,
        helix_radius: 1.0,
        links,
    };
    let path = circular(&Region::empty(), &vault).expect("the vault ring posts");
    let (bite, where_) = posted_opening_bite(&vault, &path.moves);
    assert!(
        bite <= stepdown + 1e-4,
        "vault posted bite {bite:.3} mm at {where_}, stepdown {stepdown}"
    );
    assert!(
        bite > 0.5,
        "vault posted bite {bite:.3} mm at {where_} never met standing stock"
    );

    let region = Region::new(vec![
        Loop::new(vec![
            Point2::new(-21.089, -17.045),
            Point2::new(21.089, -17.045),
            Point2::new(21.089, 17.045),
            Point2::new(-21.089, 17.045),
        ])
        .unwrap(),
        Loop::new(vec![
            Point2::new(-3.643, -6.377),
            Point2::new(3.643, -6.377),
            Point2::new(3.643, 6.377),
            Point2::new(-3.643, 6.377),
        ])
        .unwrap(),
    ])
    .unwrap();
    let mut blend_links = Links::PLANAR;
    blend_links.level = Link::Retract;
    blend_links.pass = Link::Retract;
    blend_links.transition = Some(Entry3D::Arc);
    blend_links.approach.plunge_height = 2.0;
    blend_links.approach.center_cutting = true;
    let blended = PocketParams {
        links: blend_links,
        tool_diameter: 8.0,
        stepover: 4.0,
        stock_to_leave: 0.0,
        clearance_z: 35.0,
        retract_z: Some(27.0),
        top_z: 25.0,
        bottom_z: 15.0,
        stepdown: 1.0,
        feed: 1000.0,
        plunge_feed: 300.0,
        climb: true,
        strategy: PocketStrategy::OffsetRings,
        entry: Entry3D::Ramp,
        helix_radius: 2.0,
        optimal_load: 0.5,
        blend_turns: true,
        blend_radius: None,
    };
    let named = pocket(&region, &blended).expect("the blend pocket posts");
    let note = named.notes.iter().find(|n| n.starts_with(BLEND_REST_FEED));
    assert!(
        note.is_some_and(|n| n.contains("2.000 mm of stock")),
        "{:?}",
        named.notes
    );
}

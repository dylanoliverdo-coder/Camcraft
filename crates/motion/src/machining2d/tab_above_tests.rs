//! Pins of `tab_above` (#8995) that the whole-model suite cannot reach: the
//! reach `d` of the [`keep_in`] rule. Review NIT 5060899260 of #9007 (worked
//! in #9257): with a reach of `d / 2` no pin and no random path of the
//! whole-model suite goes red (review mutation M1), so this pin places a cut
//! of the lower ring between `d / 2` and `d` from a tab of the band above,
//! off the cuts of that band.

use super::*;
use crate::machining2d::contour_params::{Lead, Side};
use crate::machining3d::Entry3D;

fn params() -> ContourParams {
    ContourParams {
        tool_diameter: 10.0,
        stock_to_leave: 0.0,
        clearance_z: 5.0,
        retract_z: 2.0,
        top_z: 0.0,
        bottom_z: -8.0,
        stepdown: 1.0,
        feed: 500.0,
        plunge_feed: 100.0,
        climb: true,
        side: Side::Outside,
        lead: Lead::None,
        tolerance: 0.01,
        tab_count: 1,
        tab_width: 5.0,
        tab_height: 2.5,
        entry: Entry3D::Plunge,
        helix_radius: 1.0,
        blend_turns: false,
        blend_radius: None,
        links: crate::links::Links::PLANAR,
        picks: Default::default(),
        stock_footprint: None,
        stock_solid: None,
    }
}

/// The ring: a circle of radius 5, its first point at the bottom. The tab
/// line of the band above stands at Y 12, so the top of the ring passes
/// 7 mm from it: between `d / 2 = 5` and `d = 10`. The band has no cuts
/// near the ring. The rule takes every arc of the ring within its reach out
/// of the keeps; a reach of `d / 2` would leave the whole keep untouched.
#[test]
fn a_lower_cut_between_half_and_full_tool_diameter_from_a_tab_above_is_taken_out() {
    let p = params();
    let pts: Vec<Point2> = (0..64)
        .map(|k| {
            let a = -std::f64::consts::PI / 2.0 + 2.0 * std::f64::consts::PI * k as f64 / 64.0;
            Point2::new(5.0 * a.cos(), 5.0 * a.sin())
        })
        .collect();
    let ring = Ring::new(pts);
    let stands = vec![vec![Point2::new(-60.0, 12.0), Point2::new(60.0, 12.0)]];
    let above = [BandAbove { top: 25.0, cuts: Vec::new(), stands }];
    let whole = vec![(0.0, ring.len)];
    let mut fit = TabFit { keeps: whole.clone(), notes: Vec::new() };
    keep_in(&ring, &mut fit, &above, &p);
    assert!(!fit.keeps.is_empty(), "the rule held the whole ring; its reach is wider than the tab's disc: {:?}", fit.keeps);
    assert_ne!(fit.keeps, whole, "the reach of the rule did not take the cut out of the keeps: {:?}", fit.keeps);
}

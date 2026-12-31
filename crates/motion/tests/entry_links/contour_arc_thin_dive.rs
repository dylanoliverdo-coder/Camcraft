//! #9115: the axial drop to the start of an Arc entry, under stock that stands
//! over Top Z by no more than the plunge height. The application gives such a
//! job `stock_top` and no `material_top`. A tool that is not centre-cutting
//! may not take that drop in the stock, on the wall side or on the bore side.
//!
//! Provenance: published CAM practice (axial plunges by non-centre-cutting
//! cutters only clear of stock); our own outlines. No vendor material
//! consulted.
//!
//! Gate map: covers camcraft_motion::machining2d (contour_entry_arc, contour_bore, contour_arc_lane, contour).

use camcraft_motion::approach::{Approach, CENTER_CUT_REFUSAL};
use camcraft_motion::cl::{MoveKind, Toolpath};
use camcraft_motion::entry::Entry3D;
use camcraft_motion::geo2d::{Loop, Point2, Region};
use camcraft_motion::links::Links;
use camcraft_motion::machining2d::{ContourParams, Lead, Side, contour};

const TOP: f64 = 25.0;
/// A floor so near to Top Z that the level at Top Z is the only deep one.
const ONE_LEVEL: f64 = TOP - 1e-3;

fn square(h: f64) -> Region {
    let pts = [(-h, -h), (h, -h), (h, h), (-h, h)].map(|(x, y)| Point2::new(x, y));
    Region::new(vec![Loop::new(pts.to_vec()).unwrap()]).unwrap()
}

/// The job of the issue: a D10 tool down to `bottom`, plunge height 5.
fn params(side: Side, stock: Option<f64>, bottom: f64, sweep: f64, center_cutting: bool) -> ContourParams {
    let over = stock.unwrap_or(TOP);
    ContourParams {
        tool_diameter: 10.0,
        stock_to_leave: 0.0,
        clearance_z: over + 10.0,
        retract_z: over + 5.0,
        top_z: TOP,
        bottom_z: bottom,
        stepdown: 5.0,
        feed: 1000.0,
        plunge_feed: 300.0,
        climb: true,
        side,
        lead: Lead::Linear { length: 6.0 },
        tolerance: 0.01,
        tab_count: 0,
        tab_width: 5.0,
        tab_height: 1.0,
        entry: Entry3D::Arc,
        helix_radius: 1.0,
        blend_turns: false,
        blend_radius: None,
        links: Links {
            approach: Approach { center_cutting, arc_sweep: sweep, plunge_height: 5.0, stock_top: stock, ..Approach::DEFAULT },
            ..Links::PLANAR
        },
        picks: Default::default(),
        stock_footprint: None,
        stock_solid: None,
    }
}

/// The refusal by name: the generator's error, or its note.
fn refused(p: &ContourParams) -> bool {
    match contour(&square(40.0), p) {
        Err(e) => e.to_string().contains(CENTER_CUT_REFUSAL),
        Ok(t) => t.notes.iter().any(|n| n.starts_with(CENTER_CUT_REFUSAL)),
    }
}

/// Where the first run of axial plunges ends: nothing is cut before it.
fn first_dive(t: &Toolpath) -> Option<f64> {
    let down = t.moves.iter().skip_while(|m| m.kind != MoveKind::Plunge);
    down.take_while(|m| m.kind == MoveKind::Plunge).last().map(|m| m.to.z)
}

#[test]
fn a_tool_that_may_not_plunge_is_refused_in_stock_under_the_plunge_height() {
    let mut passed = Vec::new();
    for side in [Side::Outside, Side::Inside] {
        for stock in [27.0, 28.0, 30.0] {
            for bottom in [ONE_LEVEL, 24.0] {
                let p = params(side, Some(stock), bottom, 30.0, false);
                if !refused(&p) {
                    let dive = contour(&square(40.0), &p).map(|t| first_dive(&t));
                    passed.push(format!("{side:?}, stock Z{stock}, bottom Z{bottom}: the first dive ends at {dive:?}"));
                }
            }
        }
    }
    assert!(passed.is_empty(), "no refusal: {passed:#?}");
}

#[test]
fn a_drop_in_air_is_not_refused() {
    for side in [Side::Outside, Side::Inside] {
        for stock in [None, Some(TOP)] {
            assert!(!refused(&params(side, stock, 24.0, 30.0, false)), "{side:?}, stock {stock:?}: the drop ends at Z25.340");
        }
        // With no sweep limit the arc starts over the stock.
        assert!(!refused(&params(side, Some(28.0), ONE_LEVEL, 0.0, false)), "{side:?}: no axial drop in the stock");
    }
    // The whole tool goes down beside the stock.
    let mut p = params(Side::Outside, Some(28.0), 24.0, 30.0, false);
    p.stock_footprint = Some(square(38.0));
    assert!(!refused(&p), "the drop is beside the stock");
}

/// The arc of the level above ran higher than the plane that the next drop
/// goes to, so a part of the column stands. That is the law under a stock to
/// Top Z; the stock over Top Z reads by the same one.
#[test]
fn the_drop_to_a_lower_level_reads_one_law_with_and_without_stock_over_top_z() {
    for (stock, bottom) in [(None, 15.0), (Some(28.0), 24.0)] {
        assert!(refused(&params(Side::Outside, stock, bottom, 0.0, false)), "stock {stock:?}, bottom Z{bottom}: two levels");
    }
}

#[test]
fn a_centre_cutting_tool_takes_the_drop_as_before() {
    for side in [Side::Outside, Side::Inside] {
        for stock in [27.0, 28.0, 30.0] {
            let t = contour(&square(40.0), &params(side, Some(stock), 24.0, 30.0, true)).unwrap();
            let end = first_dive(&t).expect("a dive");
            assert!((end - 26.339_746).abs() < 1e-3, "{side:?}, stock Z{stock}: the first dive ends at Z{end}");
        }
    }
}

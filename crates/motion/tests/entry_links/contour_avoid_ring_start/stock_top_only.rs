//! #9133: stock over Top Z that only `stock_top` states. The application
//! leaves `material_top` empty where the stock over Top Z is not higher than
//! the plunge height. The link from a Helix transition, and each start, piece
//! and lead beside a "Do not touch" item, then read the top of the stock as
//! Top Z: 7 mm cut at a stepdown of 4 mm, with no note.
//!
//! Provenance: the inputs of issue #9133 and of its comments, our own test;
//! no vendor material.

use camcraft_motion::cl::Toolpath;
use camcraft_motion::entry::Entry3D;
use camcraft_motion::geo2d::Point2;
use camcraft_motion::links::Link;
use camcraft_motion::machining2d::{ContourParams, Lead, Side, contour, contour_along_chain_avoid, contour_avoid};

use super::{EPS, R, STEP, deepest_in, item, params, square};

/// Top of the stock: the first level is Top Z, and takes 3 mm.
const STOCK: f64 = 3.0;
const LEADS: [Lead; 3] = [Lead::Arc { radius: 2.0 }, Lead::Linear { length: 3.0 }, Lead::Perpendicular { length: 5.0 }];

/// `p` with stock to `STOCK` as the application states it.
fn under_stock(mut p: ContourParams, bottom_z: f64) -> ContourParams {
    p.links.approach.plunge_height = 5.0;
    p.links.approach.stock_top = Some(STOCK);
    p.links.approach.material_top = None;
    p.bottom_z = bottom_z;
    p
}

/// The rapid in stock or the feed deeper than one stepdown, over the whole path.
fn fault(t: &Toolpath) -> Option<String> {
    let [(feed, i), (rapid, j)] = deepest_in(t, STOCK, R, 0);
    let at = |k: usize| format!("move {k} {:?} -> {:?}", t.moves[k].from, t.moves[k].to);
    if !(t.is_chained() && t.all_finite()) {
        return Some("the motion is not kept".into());
    }
    if rapid > EPS {
        return Some(format!("{} is a rapid in {rapid:.3} mm of stock", at(j)));
    }
    (feed > STEP + EPS).then(|| format!("{} cuts {feed:.3} mm", at(i)))
}

#[test]
fn the_link_from_the_helix_starts_at_the_top_that_only_the_stock_states() {
    let mut p = under_stock(params(Entry3D::Arc, Lead::Perpendicular { length: 3.0 }, Link::Clearance), -4.0);
    p.links.transition = Some(Entry3D::Helix);
    p.links.approach.helix_min_radius = 2.0;
    p.helix_radius = 10.0;
    let t = contour(&square(20.0), &p).expect("the input of issue #9133");
    assert_eq!(fault(&t), None);
    assert!(t.notes.iter().any(|n| n.contains("the link from the helix")), "the extra cut is named: {:?}", t.notes);
}

/// The item stands from under the first level (top Z-0.5) or the second one
/// (top Z-5). It moves the start, the orbit or a lead, or it trims the ring.
#[test]
fn a_ring_beside_an_item_cuts_one_stepdown_under_stock_that_only_the_stock_states() {
    let sweep = |entry: Entry3D, level: Link| -> Vec<String> {
        let mut bad = Vec::new();
        for (x, y) in [(-8.0, -13.0), (-5.0, -13.0), (-8.0, -19.0), (-20.0, -10.0)] {
            for (top, bottom) in [(-0.5, -4.0), (-0.5, -8.0), (-5.0, -8.0), (-5.0, -12.0)] {
                for lead in LEADS {
                    let p = under_stock(params(entry, lead, level), bottom);
                    let t = contour_avoid(&square(20.0), &p, &item(x, y, top)).expect("a path at each place");
                    bad.extend(fault(&t).map(|why| format!("({x}, {y}) to Z{top}, {entry:?}, {level:?}, {lead:?}, Bottom Z{bottom}: {why}")));
                }
            }
        }
        bad
    };
    let bad: Vec<String> = std::thread::scope(|s| {
        let runs: Vec<_> = [Entry3D::Plunge, Entry3D::Ramp, Entry3D::Helix]
            .into_iter()
            .flat_map(|entry| [Link::Clearance, Link::KeepDown].map(|level| (entry, level)))
            .map(|(entry, level)| s.spawn(move || sweep(entry, level)))
            .collect();
        runs.into_iter().flat_map(|r| r.join().expect("the sweep ran")).collect()
    });
    assert!(bad.is_empty(), "{} paths\n{}", bad.len(), bad.join("\n"));
}

#[test]
fn an_open_contour_beside_an_item_cuts_one_stepdown_under_stock_that_only_the_stock_states() {
    let line = [Point2::new(-20.0, 0.0), Point2::new(20.0, 0.0)];
    let mut bad = Vec::new();
    for (x, y) in [(-2.0, -2.0), (-20.0, -2.0)] {
        for (top, bottom) in [(-0.5, -4.0), (-0.5, -8.0), (-5.0, -8.0)] {
            for lead in [Lead::None, Lead::Perpendicular { length: 3.0 }] {
                let mut p = under_stock(params(Entry3D::Plunge, lead, Link::Clearance), bottom);
                p.side = Side::Auto;
                let t = contour_along_chain_avoid(&line, &p, &item(x, y, top)).expect("an open contour");
                bad.extend(fault(&t).map(|why| format!("({x}, {y}) to Z{top}, {lead:?}, Bottom Z{bottom}: {why}")));
            }
        }
    }
    assert!(bad.is_empty(), "{} paths\n{}", bad.len(), bad.join("\n"));
}

/// The item takes the room of the lead-out from the first level under Top Z on
/// (#9057), so that level cannot stay down.
#[test]
fn a_kept_down_lead_out_cuts_one_stepdown_under_stock_that_only_the_stock_states() {
    let mut bad = Vec::new();
    for entry in [Entry3D::Plunge, Entry3D::Ramp] {
        for x in [-1.0, 1.0, 3.0, 5.0, 7.0] {
            let mut p = under_stock(params(entry, Lead::Arc { radius: 5.0 }, Link::KeepDown), -4.0);
            p.side = Side::Outside;
            let t = contour_avoid(&square(10.0), &p, &item(x, -21.0, -0.5)).expect("a boss beside the box");
            bad.extend(fault(&t).map(|why| format!("{entry:?}, box at {x}: {why}")));
        }
    }
    assert!(bad.is_empty(), "{} paths\n{}", bad.len(), bad.join("\n"));
}

/// #8835 beside an item: the helix of a transition and its link.
#[test]
fn a_helix_transition_beside_an_item_cuts_one_stepdown_under_stock_that_only_the_stock_states() {
    let sweep = |entry: Entry3D, radius: f64| -> Vec<String> {
        let mut bad = Vec::new();
        for (x, y) in super::places().step_by(4) {
            for lead in [Lead::None, Lead::Linear { length: 3.0 }, Lead::Arc { radius: 2.0 }] {
                let mut p = under_stock(params(entry, lead, Link::Clearance), -4.0);
                p.links.transition = Some(Entry3D::Helix);
                p.helix_radius = radius;
                let t = contour_avoid(&square(20.0), &p, &item(x, y, -0.5)).expect("a path at each place");
                bad.extend(fault(&t).map(|why| format!("({x}, {y}), {entry:?}, {lead:?}, radius {radius}: {why}")));
            }
        }
        bad
    };
    let bad: Vec<String> = std::thread::scope(|s| {
        let runs: Vec<_> = [Entry3D::Plunge, Entry3D::Arc]
            .into_iter()
            .flat_map(|entry| [1.0, 3.0, 10.0].map(|radius| (entry, radius)))
            .map(|(entry, radius)| s.spawn(move || sweep(entry, radius)))
            .collect();
        runs.into_iter().flat_map(|r| r.join().expect("the sweep ran")).collect()
    });
    assert!(bad.is_empty(), "{} paths\n{}", bad.len(), bad.join("\n"));
}

/// Stock that ends at Top Z adds no pass.
#[test]
fn stock_that_ends_at_top_z_leaves_each_path_as_it_was() {
    for entry in [Entry3D::Plunge, Entry3D::Ramp, Entry3D::Helix] {
        for lead in LEADS {
            let run = |stock_top: Option<f64>| {
                let mut p = params(entry, lead, Link::Clearance);
                p.links.approach.stock_top = stock_top;
                contour_avoid(&square(20.0), &p, &item(-8.0, -13.0, -5.0)).expect("a path").moves
            };
            assert_eq!(run(Some(0.0)), run(None), "{entry:?}, {lead:?}");
        }
    }
}

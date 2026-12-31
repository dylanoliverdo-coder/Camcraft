//! #9037: the passes that open the leads of a ring in a later depth band.
//! They start from the top of the stock, also where it is carried over Top Z,
//! no rapid of them goes into it, and no lane is cut two times. A lead-in
//! that the band above cut on the same slope needs none of them.
//!
//! Provenance: our own meshes and axial engagement check; no vendor material
//! consulted.
//!
//! Gate map: covers camcraft_motion::machining2d (contour, contour_avoid_emit, contour_band_start, contour_avoid_start, contour_arc_lane).

use camcraft_motion::approach::Compensation;
use camcraft_motion::cl::{Move, MoveKind, Toolpath};
use camcraft_motion::entry::Entry3D;
use camcraft_motion::links::Link;
use camcraft_motion::machining2d::{ContourParams, Lead};

use super::contour_band_order_ridge::{EACH_ARM, STEP, TOP, assert_safe, bites, bites_from, params, paths, paths_of, stepped};

const STEPPED: &str = "the depth bands above left stock";

/// The first move of the later band at the tower: the base is cut to Z 0
/// before the tool comes back to the tower.
fn later(t: &Toolpath) -> usize {
    t.moves.iter().position(|m| m.kind != MoveKind::Rapid && m.to.z < 1e-6).unwrap()
}

/// Stock carried `stock` high, with the stock's top in `material_top` or not.
fn carried(height: f64, transition: Option<Entry3D>, (stock, plunge, retract): (f64, f64, f64), tilted: bool, known: bool) -> ContourParams {
    let mut p = params(height, Link::Retract, transition);
    (p.clearance_z, p.retract_z) = (stock + 10.0, retract);
    p.links.level = Link::KeepDown;
    let a = &mut p.links.approach;
    (a.stock_top, a.material_top) = (Some(stock), known.then_some(stock));
    (a.plunge_height, a.rapid_at_stock_cap) = (plunge, tilted);
    p
}

/// Stock carried over Top Z by no more than the plunge height is not in
/// `material_top`, and the stock of a tilted frame never is. The leads of the
/// later band start from its top all the same, and no rapid goes into it.
/// The first rapid of the job stops over the stock's own top in a tilted
/// frame too (#9114), so every rapid of every row is read from move 0.
#[test]
fn the_leads_of_a_later_band_step_down_from_the_carried_stock() {
    // ((stock, plunge height, retract), tilted, `material_top` is known, every rapid is read)
    let rows = [
        ((28.0, 5.0, 33.0), false, false, true),
        ((30.0, 5.0, 35.0), false, false, true),
        ((35.0, 2.0, 27.0), false, true, true),
        ((30.0, 5.0, 35.0), true, false, true),
        ((30.0, 5.0, 27.0), true, false, true),
        ((30.0, 2.0, 35.0), true, false, true),
        ((35.0, 2.0, 40.0), true, false, true),
    ];
    let mut bad = Vec::new();
    for (heights, tilted, known, all) in rows {
        for transition in EACH_ARM {
            for height in [0.0, 4.0] {
                for (word, t) in paths(-60.0, 30.0, &carried(height, transition, heights, tilted, known)) {
                    let feed = &bites(&t, heights.0)[0];
                    let rapid = &bites_from(&t, heights.0, if all { 0 } else { later(&t) })[1];
                    if feed.0 > STEP + 1e-3 || rapid.0 > 1e-3 {
                        bad.push(format!("{word} {heights:?} tilted {tilted} {transition:?} height {height}: feed {:.3} {}, rapid {:.3} {}", feed.0, feed.1, rapid.0, rapid.1));
                    }
                }
            }
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// Where the descents onto the tower from the later band on end.
fn descents(t: &Toolpath) -> Vec<f64> {
    let down = |m: &Move| m.kind == MoveKind::Feed && m.from.z > m.to.z + 1e-6 && m.to.x < -20.0;
    let moves = &t.moves[later(t)..];
    moves.iter().zip(moves.iter().skip(1)).filter(|(m, n)| down(m) && !down(n)).map(|(m, _)| m.to.z).collect()
}

/// `wall_arc_to` can step its own lane (#9058). Where the leads were stepped
/// first, it does not cut a plane again: one arc for each plane. The second
/// row has a retract plane under the stock.
#[test]
fn the_stepped_lane_of_an_arc_is_cut_one_time() {
    let mut p = params(0.0, Link::Retract, Some(Entry3D::Arc));
    p.links.level = Link::KeepDown;
    let low = carried(0.0, Some(Entry3D::Arc), (35.0, 2.0, 27.0), false, true);
    for (p, planes) in [(p, vec![20.0, 15.0, 10.0, 5.0]), (low, vec![30.0, 25.0, 20.0, 15.0, 10.0, 5.0])] {
        for (word, t) in paths(-60.0, 30.0, &p) {
            let ends: Vec<f64> = descents(&t).into_iter().filter(|z| *z > STEP - 1e-6).collect();
            assert_eq!(ends, planes, "{word}: {:?}", t.notes);
        }
    }
}

/// The band above cut the same sloped lead-in one stepdown higher: it is open,
/// so nothing is stepped, and compensation in the control is not refused.
#[test]
fn a_slope_that_the_band_above_cut_is_open() {
    for compensation in [Compensation::Computer, Compensation::Control, Compensation::Wear] {
        for transition in [None, Some(Entry3D::Plunge)] {
            for height in [2.0, 4.0] {
                let mut p = params(height, Link::Retract, transition);
                p.links.level = Link::Retract;
                p.lead = Lead::Perpendicular { length: 8.0 };
                p.links.approach.compensation = compensation;
                for (word, t) in paths(-60.0, 30.0, &p) {
                    let label = format!("{word} {compensation:?} {transition:?} height {height}");
                    assert_safe(&label, &t);
                    assert!(!t.notes.iter().any(|n| n.contains(STEPPED)), "{label}: {:?}", t.notes);
                }
            }
        }
    }
}

/// #3132: with no lead-in the wall arc stands down, on the passes too, also
/// where an extension or a lead-out gives the ring a lead.
#[test]
fn with_no_lead_in_no_pass_is_entered_by_the_arc() {
    for (ext_in, out) in [(4.0, None), (0.0, Some(Lead::Linear { length: 6.0 }))] {
        let mut p = params(0.0, Link::Retract, Some(Entry3D::Arc));
        p.links.level = Link::KeepDown;
        p.lead = Lead::None;
        (p.links.approach.ext_in, p.links.approach.lead_out) = (ext_in, out);
        for (word, t) in paths(-60.0, 30.0, &p) {
            let label = format!("{word} ext {ext_in} out {out:?}");
            assert_safe(&label, &t);
            assert!(descents(&t).is_empty(), "{label}: {:?} {:?}", descents(&t), t.notes);
        }
    }
}

/// #9114 review round 4 (SF-D, M3b): the fresh-top ramp of a descent that
/// runs `ramp_to_depth` stops over the carried stock in a tilted frame
/// too - the stock-ceiling law of #9114 on the ramp's own line (the
/// fresh-top `zf` of `contour_wall_ramp`). The first engagement is the
/// Ramp, so its arm stands the ramp at the top of the job, where
/// `fresh_top` holds. Reading the entry's top instead would end the
/// descent inside the stock: both rows stand the stock over Top Z by
/// more than the plunge height, so the entry's top and the stock
/// ceiling part company, and `material_top` is unknown - the tilted
/// frame's own case. The rows are the M3a rows with the ramp to depth
/// on; the later bands keep the M3a law, which this file pins above.
#[test]
fn the_ramp_to_depth_of_a_fresh_top_stops_over_the_carried_stock() {
    // ((stock, plunge height, retract), tilted).
    let rows = [((35.0, 2.0, 40.0), true), ((30.0, 2.0, 35.0), true)];
    let mut bad = Vec::new();
    for (heights, tilted) in rows {
        for height in [0.0, 4.0] {
            let mut p = carried(height, None, heights, tilted, false);
            // The first engagement's arm is the Ramp: wall_ramp stands at
            // the top of the job, where `fresh_top` holds.
            p.entry = Entry3D::Ramp;
            p.links.approach.ramp_to_depth = true;
            for (word, t) in paths(-60.0, 30.0, &p) {
                let label = format!("{word} {heights:?} tilted {tilted} height {height}");
                // The ramp stands: a graze would not pin the ramp's line.
                assert!(!t.notes.iter().any(|n| n.contains("cannot stand")), "{label}: the ramp did not stand; notes {:?}", t.notes);
                // The fresh-top descent: every rapid before the first feed
                // ends over the stock (the #9114 rapid law). The deepest
                // end is the ramp's own stop.
                let deepest = t
                    .moves
                    .iter()
                    .take_while(|m| m.kind != MoveKind::Feed)
                    .filter(|m| m.kind == MoveKind::Rapid)
                    .map(|m| m.to.z)
                    .fold(f64::INFINITY, f64::min);
                if deepest < heights.0 - 1e-3 {
                    bad.push(format!("{label}: the fresh-top ramp ends {:.3} mm in stock (Z{deepest:.3}, stock Z{:.3})", heights.0 - deepest, heights.0));
                }
            }
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// With the step of the base at Z 18 only the lane of the transition Arc is
/// shut, not the leads. `wall_arc_to` steps that lane itself (#9058), so a
/// compensated job is cut there, not refused.
#[test]
fn a_shut_lane_alone_does_not_refuse_compensation() {
    let mut f = stepped(-60.0, 0.0, &[(10.0, TOP)]);
    let n = f.len();
    f.extend(stepped(30.0, 0.0, &[(20.0, 18.0), (10.0, TOP)]));
    let all = f.len();
    for compensation in [Compensation::Control, Compensation::Wear] {
        for level in [Link::Retract, Link::Clearance] {
            for height in [0.0, 2.0, 4.0] {
                let mut p = params(height, Link::Retract, Some(Entry3D::Arc));
                (p.links.level, p.links.approach.compensation) = (level, compensation);
                p.lead = Lead::Perpendicular { length: 8.0 };
                for (word, t) in paths_of((f.clone(), [0..n, n..all]), &p) {
                    assert_safe(&format!("{word} {compensation:?} {level:?} height {height}"), &t);
                }
            }
        }
    }
}

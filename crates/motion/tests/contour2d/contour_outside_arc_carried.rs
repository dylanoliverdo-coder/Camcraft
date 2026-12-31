//! #8978: an Outside 2D Contour with an Arc entry or an Arc level transition, over carried stock that stands above the
//! retract plane. The rapid to the start of each arc went across at the retract plane, 5 mm deep in that stock. It goes
//! over the stock since #9038 (`contour_arc_lane::lift_plane`); #8840 alone did not repair it.
//!
//! Provenance: the job of the issue, our own synthetic fixture; no vendor material consulted.
//!
//! Gate map (#8978): covers camcraft_motion::machining2d (contour_entry_arc, contour_arc_lane, contour_step).

use camcraft_motion::cl::{MoveKind, Toolpath};
use camcraft_motion::entry::Entry3D;
use camcraft_motion::geo2d::{Point2, Region};
use camcraft_motion::links::{Link, Links};
use camcraft_motion::machining2d::{ContourParams, Lead, Side, contour};

use super::contour_bore_standin_rapid::{common_params, deepest_rapid, rect_ccw};

/// The retract plane of the job, and the carried stock 5 mm over it.
const RETRACT: f64 = 27.0;
const CARRIED: f64 = 32.0;

/// The square of the issue, 20 x 20 about the origin.
fn square() -> Region {
    Region::new(vec![rect_ccw(-10.0, -10.0, 10.0, 10.0)]).unwrap()
}

/// The job of the issue: D6, Top 25, Bottom 13, stepdown 4, clearance 35, retract 27, an Arc lead of 1.3.
fn job(entry: Entry3D, transition: Option<Entry3D>, link: Link, carried: Option<f64>) -> ContourParams {
    let mut p = common_params(6.0, entry, Lead::Arc { radius: 1.3 });
    p.side = Side::Outside;
    (p.bottom_z, p.stepdown) = (13.0, 4.0);
    p.links = Links { level: link, pass: link, transition, ..p.links };
    p.links.approach.material_top = carried;
    p
}

/// The heights at which a rapid goes across, the lowest first.
fn across(tp: &Toolpath) -> Vec<f64> {
    let mut z: Vec<f64> = tp
        .moves
        .iter()
        .filter(|m| m.kind == MoveKind::Rapid && (m.to.x - m.from.x).hypot(m.to.y - m.from.y) > 1e-6)
        .map(|m| m.from.z.min(m.to.z))
        .collect();
    z.sort_by(f64::total_cmp);
    z
}

/// The deepest rapid in stock that stands to `top` everywhere until the path cuts it.
fn in_stock(tp: &Toolpath, top: f64) -> (usize, f64, usize) {
    deepest_rapid(tp, 3.0, Point2::new(-25.0, -25.0), Point2::new(25.0, 25.0), top)
}

/// The two rows of the issue. The traverse goes over the stock by the plunge height, and stays under the clearance plane.
#[test]
fn the_rows_of_the_issue_go_across_over_the_carried_stock() {
    for (name, entry, transition, link) in [
        ("Arc entry, Clearance links", Entry3D::Arc, None, Link::Clearance),
        ("Plunge entry, Arc transition, Retract links", Entry3D::Plunge, Some(Entry3D::Arc), Link::Retract),
    ] {
        let p = job(entry, transition, link, Some(CARRIED));
        let tp = contour(&square(), &p).unwrap_or_else(|e| panic!("{name}: {e}"));
        let z = across(&tp);
        assert!(z.len() >= 2, "{name}: no traverse between levels to judge: {z:?}");
        assert!(z[0] >= CARRIED + p.links.approach.plunge_height - 1e-9, "{name}: a rapid goes across at {:.3}: {z:?}", z[0]);
        assert!(z.iter().all(|&z| z <= p.clearance_z + 1e-9), "{name}: over the clearance plane: {z:?}");
        let (at, deep, count) = in_stock(&tp, CARRIED);
        assert!(deep <= 0.05, "{name}: {count} rapid(s) in stock, the worst is move {at}, {deep:.3} mm");
    }
}

/// Without stock over the retract plane, the traverse stays on that plane.
#[test]
fn without_carried_stock_the_traverse_stays_on_the_retract_plane() {
    for carried in [None, Some(RETRACT - 1.0)] {
        let p = job(Entry3D::Plunge, Some(Entry3D::Arc), Link::Retract, carried);
        let tp = contour(&square(), &p).unwrap();
        assert_eq!(across(&tp).first(), Some(&RETRACT), "carried {carried:?}");
        assert!(in_stock(&tp, carried.unwrap_or(p.top_z)).1 <= 0.05, "carried {carried:?}");
    }
}

/// Each Outside job with an Arc in it: no rapid is in the carried stock. Stock that stands near the clearance plane
/// leaves no room for the whole plunge height.
#[test]
fn no_outside_arc_job_rapids_through_the_carried_stock() {
    let any = [None, Some(Entry3D::Plunge), Some(Entry3D::Ramp), Some(Entry3D::Helix), Some(Entry3D::Arc)];
    let arcs = any
        .into_iter()
        .map(|t| (Entry3D::Arc, t))
        .chain([Entry3D::Plunge, Entry3D::Ramp, Entry3D::Helix].map(|e| (e, Some(Entry3D::Arc))));
    let mut judged = 0;
    for (entry, transition) in arcs {
        for link in [Link::Retract, Link::Clearance, Link::KeepDown] {
            for lead in [Lead::None, Lead::Arc { radius: 1.3 }] {
                for (climb, carried) in [(true, CARRIED), (false, CARRIED), (true, 34.8)] {
                    let name = format!("{entry:?}, {transition:?}, {link:?}, {lead:?}, climb {climb}, stock to {carried}");
                    let p = ContourParams { lead, climb, ..job(entry, transition, link, Some(carried)) };
                    let tp = contour(&square(), &p).unwrap_or_else(|e| panic!("{name}: {e}"));
                    let (at, deep, count) = in_stock(&tp, carried);
                    assert!(deep <= 0.05, "{name}: {count} rapid(s) in stock, the worst is move {at}, {deep:.3} mm");
                    assert!(tp.is_chained() && tp.all_finite(), "{name}: broken path");
                    judged += 1;
                }
            }
        }
    }
    assert_eq!(judged, 144);
}

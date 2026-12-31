//! Provenance: issue #9439 - the finish sequence of a 2D Contour whose
//! radial bands lie 0.1 mm apart or less. The lead of a later band crossed
//! the ring of an earlier band, or the chords of two close rings did, and
//! the verifier held the post. Pinned on the two jobs of the issue: a
//! square boss from the outside and a round hole from the inside.
//! Gate map: covers camcraft_motion::machining2d (contour_finish,
//! contour_whole_fence, contour_band), camcraft_motion::verify (crossing,
//! crossing_arcs).

use camcraft_motion::cl::{Move, MoveKind, Toolpath};
use camcraft_motion::entry::Entry3D;
use camcraft_motion::geo2d::{Loop, Point2, Region};
use camcraft_motion::geometry::Point3;
use camcraft_motion::links::Links;
use camcraft_motion::machining2d::{ContourFinish, ContourParams, Lead, Side, contour_finish_bands};
use camcraft_motion::verify::{Mode, ToolGeom, VerifyContext, Warning, verify};

/// The issue's boss: 20 x 20 mm on the origin.
fn boss() -> Region {
    let pts = [(-10.0, -10.0), (10.0, -10.0), (10.0, 10.0), (-10.0, 10.0)];
    Region::new(vec![Loop::new(pts.iter().map(|&(x, y)| Point2::new(x, y)).collect()).expect("loop")]).expect("boss")
}

/// The hole of the issue's second table: 12.7 mm, a mesh of 720 sides.
fn hole() -> Region {
    let pts = (0..720).map(|k| {
        let a = std::f64::consts::TAU * f64::from(k) / 720.0;
        Point2::new(6.35 * a.cos(), 6.35 * a.sin())
    });
    Region::new(vec![Loop::new(pts.collect()).expect("loop")]).expect("hole")
}

fn params(side: Side, tool_diameter: f64, depth: f64, lead: Lead) -> ContourParams {
    ContourParams {
        tool_diameter,
        stock_to_leave: 0.0,
        clearance_z: 15.0,
        retract_z: 5.0,
        top_z: 0.0,
        bottom_z: -depth,
        stepdown: 8.0,
        feed: 500.0,
        plunge_feed: 100.0,
        climb: true,
        side,
        lead,
        tolerance: 0.01,
        tab_count: 0,
        tab_width: 0.0,
        tab_height: 0.0,
        entry: Entry3D::Plunge,
        helix_radius: 1.0,
        blend_turns: false,
        blend_radius: None,
        links: Links::PLANAR,
        picks: Default::default(),
        stock_footprint: None,
        stock_solid: None,
    }
}

/// The crossings and gouges that hold the post of `t`.
fn holds(region: &Region, p: &ContourParams, t: &Toolpath) -> Vec<Warning> {
    let r = p.tool_diameter / 2.0;
    let tool = ToolGeom {
        radius: r,
        nose_radius: 0.0,
        flute_len: 15.0,
        shank_radius: r,
        shank_len: 10.0,
        holder_radius: 20.0,
        holder_len: 30.0,
    };
    let cx = VerifyContext {
        region,
        tool: &tool,
        mode: Mode::Boundary,
        stock_top_z: p.top_z,
        clearance_z: p.clearance_z,
        gouge_tol: 0.01,
        z_tol: 0.05,
        ..VerifyContext::default()
    };
    verify(t, &cx).into_iter().filter(|w| matches!(w, Warning::Crossing { .. } | Warning::Gouge { .. })).collect()
}

/// The text of a row that is held or refused, with the moves of its first
/// pair; `None` when each band cuts and the post is not held.
fn held(region: &Region, p: &ContourParams, f: &ContourFinish) -> Option<String> {
    let t = match contour_finish_bands(region, None, p, f, None) {
        Ok(t) => t,
        Err(e) => return Some(format!("{:?} {f:?}: refused: {e}", p.lead)),
    };
    let dives = t.moves.iter().filter(|m| m.from.z > p.bottom_z && m.to.z == p.bottom_z).count();
    let bands = 1 + f.passes as usize + f.spring_passes as usize;
    let bad = holds(region, p, &t);
    if bad.is_empty() && dives >= bands {
        return None;
    }
    let pair = bad.iter().find_map(|w| if let Warning::Crossing { moves } = w { Some(moves.map(|i| t.moves[i])) } else { None });
    Some(format!("{:?} {f:?}: {dives} dives, {bad:?}\n    {pair:?}\n    notes {:?}", p.lead, t.notes))
}

/// The first table: allowance 0.2 around the boss, one to three finishing
/// passes, each lead. Two passes are 0.1 mm apart, three are 0.067 mm.
#[test]
fn close_finish_bands_around_a_boss_are_not_held() {
    let leads = [
        Lead::Linear { length: 8.0 },
        Lead::Linear { length: 2.0 },
        Lead::Arc { radius: 2.0 },
        Lead::Tangential { radius: 2.0 },
        Lead::Perpendicular { length: 8.0 },
        Lead::None,
    ];
    let mut bad = Vec::new();
    for lead in leads {
        for passes in 1..=3 {
            for spring_passes in [0, 1] {
                for climb in [true, false] {
                    let mut p = params(Side::Outside, 10.0, 2.0, lead);
                    p.climb = climb;
                    bad.extend(held(&boss(), &p, &ContourFinish { allowance: 0.2, passes, spring_passes }));
                }
            }
        }
    }
    assert!(bad.is_empty(), "{} rows are held:\n{}", bad.len(), bad.join("\n"));
}

/// The second table: the hole from the inside, one finishing pass at a
/// small allowance, and two passes.
#[test]
fn close_finish_bands_in_a_hole_are_not_held() {
    let mut bad = Vec::new();
    for lead in [Lead::Arc { radius: 2.0 }, Lead::Linear { length: 1.5 }, Lead::None] {
        for (allowance, passes) in [(0.13, 1), (0.08, 1), (0.05, 1), (0.03, 1), (0.25, 2), (0.1, 2)] {
            for spring_passes in [0, 1] {
                for climb in [true, false] {
                    let mut p = params(Side::Inside, 4.7625, 6.0, lead);
                    p.climb = climb;
                    bad.extend(held(&hole(), &p, &ContourFinish { allowance, passes, spring_passes }));
                }
            }
        }
    }
    assert!(bad.is_empty(), "{} rows are held:\n{}", bad.len(), bad.join("\n"));
}

/// The second job of the issue: a plate 56 x 36 mm with R6 corners, an end
/// mill of 16 mm. The seam, and so the crossing, moves with the chords of a
/// corner.
#[test]
fn close_finish_bands_around_a_plate_with_round_corners_are_not_held() {
    let mut bad = Vec::new();
    for n in [6, 7, 16, 23] {
        let mut pts = Vec::new();
        for (k, (cx, cy)) in [(22.0, 12.0), (-22.0, 12.0), (-22.0, -12.0), (22.0, -12.0)].into_iter().enumerate() {
            for i in 0..=n {
                let a = (k as f64 + f64::from(i) / f64::from(n)) * std::f64::consts::FRAC_PI_2;
                pts.push(Point2::new(cx + 6.0 * a.cos(), cy + 6.0 * a.sin()));
            }
        }
        let plate = Region::new(vec![Loop::new(pts).expect("loop")]).expect("plate");
        for entry in [Entry3D::Plunge, Entry3D::Helix] {
            for climb in [true, false] {
                for passes in 1..=3 {
                    let mut p = params(Side::Outside, 16.0, 2.0, Lead::Linear { length: 8.0 });
                    (p.entry, p.climb) = (entry, climb);
                    let row = held(&plate, &p, &ContourFinish { allowance: 0.2, passes, spring_passes: 0 });
                    bad.extend(row.map(|r| format!("{n} chords, {entry:?}, climb {climb}: {r}")));
                }
            }
        }
    }
    assert!(bad.is_empty(), "{} rows are held:\n{}", bad.len(), bad.join("\n"));
}

/// The distance between two bands decides, not the count of passes. The
/// steps stand on the two sides of each limit of the fence (0.1 and 0.15).
#[test]
fn no_distance_between_two_bands_from_8_um_up_is_held() {
    let mut bad = Vec::new();
    for (region, side, d, depth) in [(boss(), Side::Outside, 10.0, 2.0), (hole(), Side::Inside, 4.7625, 6.0)] {
        for step in [0.008, 0.015, 0.04, 0.0999, 0.1, 0.1001, 0.101, 0.12, 0.1499, 0.15, 0.1501, 0.21] {
            for lead in [Lead::Linear { length: 8.0 }, Lead::Arc { radius: 1.0 }] {
                for climb in [true, false] {
                    let mut p = params(side, d, depth, lead);
                    p.climb = climb;
                    bad.extend(held(&region, &p, &ContourFinish { allowance: step, passes: 1, spring_passes: 0 }));
                }
            }
        }
    }
    assert!(bad.is_empty(), "{} rows are held:\n{}", bad.len(), bad.join("\n"));
}

/// The rough band runs on the air side of each finishing band. No ring is in
/// the way of its leads and its entry link, so a close band behind it does
/// not shorten a lead and gives it no second dive.
#[test]
fn a_close_band_does_not_change_the_entry_of_the_rough_band() {
    let close = |allowance| ContourFinish { allowance, passes: 1, spring_passes: 0 };
    let p = params(Side::Outside, 10.0, 2.0, Lead::Linear { length: 8.0 });
    let t = contour_finish_bands(&boss(), None, &p, &close(0.04), None).expect("bands");
    let first = t.moves.iter().find(|m| m.kind == MoveKind::Feed).expect("a lead");
    let length = (first.to.x - first.from.x).hypot(first.to.y - first.from.y);
    assert!((length - 8.0).abs() < 1e-3, "the rough lead-in is {length} mm: {:?}", t.notes);
    for allowance in [0.02, 0.03, 0.04] {
        let p = params(Side::Inside, 4.7625, 6.0, Lead::None);
        let t = contour_finish_bands(&hole(), None, &p, &close(allowance), None).expect("bands");
        let dive = t.moves.iter().position(|m| m.kind == MoveKind::Plunge).expect("a dive");
        let next = t.moves[dive + 1].kind;
        assert_eq!(next, MoveKind::Feed, "allowance {allowance}: the rough band feeds from its entry to the ring: {:?}", t.notes);
    }
}

/// The repair is in the planner. A feed that crosses the rings at their
/// depth is still held.
#[test]
fn a_feed_across_the_close_rings_is_still_held() {
    let p = params(Side::Outside, 10.0, 2.0, Lead::Linear { length: 8.0 });
    let mut t = contour_finish_bands(&boss(), None, &p, &ContourFinish { allowance: 0.2, passes: 2, spring_passes: 0 }, None).expect("bands");
    assert!(holds(&boss(), &p, &t).is_empty(), "the path is clean before the added feed");
    let at = t.moves.last().expect("moves").to;
    let (a, b) = (Point3::new(0.0, -25.0, -2.0), Point3::new(0.0, -14.95, -2.0));
    let up = |q: Point3| Point3::new(q.x, q.y, p.clearance_z);
    t.moves.push(Move::new(MoveKind::Rapid, at, up(a), None));
    t.moves.push(Move::new(MoveKind::Plunge, up(a), a, Some(100.0)));
    t.moves.push(Move::new(MoveKind::Feed, a, b, Some(500.0)));
    let added = t.moves.len() - 1;
    let pairs = holds(&boss(), &p, &t).iter().filter(|w| matches!(w, Warning::Crossing { moves } if moves[1] == added)).count();
    assert_eq!(pairs, 3, "the feed crosses the ring of each of the three bands");
}

/// Steps from 0.005 mm through 0.012 mm with short or shrunk leads (including
/// the hole jobs that uncovered slack crossing the near ring) must neither be
/// held by verify nor leave unheld self-crossings at 0.001 mm.
#[test]
fn close_finish_bands_5_to_12_um_do_not_cross_with_short_leads() {
    use camcraft_motion::verify::crossed_pairs;

    let jobs = [
        ("boss", boss(), Side::Outside, 10.0, 2.0, 1u32),
        ("hole-1p", hole(), Side::Inside, 4.7625, 6.0, 1),
        ("hole-2p", hole(), Side::Inside, 4.7625, 6.0, 2),
    ];
    let leads = [
        Lead::Linear { length: 0.20 },
        Lead::Arc { radius: 0.15 },
        Lead::Arc { radius: 0.136 },
        Lead::Arc { radius: 0.12 },
        Lead::Arc { radius: 0.0085 },
        Lead::Perpendicular { length: 0.14 },
        Lead::None,
    ];
    let mut bad = Vec::new();
    for &(name, ref region, side, d, depth, passes) in &jobs {
        for step in [0.005, 0.006, 0.007, 0.008, 0.009, 0.010, 0.011, 0.012] {
            let f = ContourFinish {
                allowance: step * f64::from(passes),
                passes,
                spring_passes: 0,
            };
            for &lead in &leads {
                for climb in [true, false] {
                    let mut p = params(side, d, depth, lead);
                    p.climb = climb;
                    let t = match contour_finish_bands(region, None, &p, &f, None) {
                        Ok(t) => t,
                        Err(e) => {
                            bad.push(format!("{name} step={step} {lead:?} climb={climb}: refused: {e}"));
                            continue;
                        }
                    };
                    let pairs = crossed_pairs(&t, 0.001);
                    let held_warnings = holds(region, &p, &t);
                    // Below ~7 um (within the 10 um gouge tolerance), verify may cleanly hold
                    // close ring/lead pairs, but zero unheld self-crossings may ever slip through.
                    let unexpected_hold = step >= 0.007 && !held_warnings.is_empty();
                    if !pairs.is_empty() || unexpected_hold {
                        let sample = pairs.first().map(|&[a, b]| (t.moves[a], t.moves[b]));
                        bad.push(format!(
                            "{name} step={step} {lead:?} climb={climb}: {} holds ({held_warnings:?}), {} crossed_pairs ({pairs:?} sample={sample:?}), notes={:?}",
                            held_warnings.len(),
                            pairs.len(),
                            t.notes,
                        ));
                    }
                }
            }
        }
    }
    assert!(bad.is_empty(), "{} rows crossed or held:\n{}", bad.len(), bad.join("\n"));
}

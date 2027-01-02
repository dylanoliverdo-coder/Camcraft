//! #10184: a 3D rough with entry Ramp and no ramp angle rides the default
//! ramp angle (`links::DEFAULT_RAMP_ANGLE`, 3 deg) along the first cut, by
//! the law of 2D Pocket (#5612): never one chord at whatever angle its
//! length gives, and never a plunge into solid in its place. Where no such
//! ramp fits, a helix stands in by name, else the operation is refused by
//! name.
//!
//! The judge is a height map of the stock of its own (`height_judge`).
//!
//! Gate map: covers camcraft_motion::machining3d (descent, descent_ramp,
//! descent_retry, reentry, ladder), camcraft_motion::approach (refusal),
//! camcraft_motion::multiaxis (rough).
//! Provenance: our own regression from the #10184 report (closed pockets of
//! 20 x 16, 50 x 36 and 110 x 70 mm, D6); no vendor material.

use super::height_judge::{HeightMap, Reading, judge};

use camcraft_motion::approach::{CENTER_CUT_REFUSAL, NO_RAMP_NO_HELIX};
use camcraft_motion::cl::{MoveKind, Toolpath};
use camcraft_motion::entry::Entry3D;
use camcraft_motion::geo2d::{Loop, Point2, Region};
use camcraft_motion::geometry::{Point3, Triangle};
use camcraft_motion::links::{DEFAULT_RAMP_ANGLE, Link, Links};
use camcraft_motion::machining2d::{GenError, PocketStrategy};
use camcraft_motion::machining3d::{Pocket3DParams, pocket3d, pocket3d_offset, pocket3d_prev, pocket3d_with_rest};
use camcraft_motion::multiaxis::{AxisControl, multiaxis_rough};
use camcraft_motion::stock_sim::{Columns, Dexel};

const STRATEGIES: [PocketStrategy; 5] =
    [PocketStrategy::Auto, PocketStrategy::Zigzag, PocketStrategy::Waterline, PocketStrategy::OffsetRings, PocketStrategy::Adaptive];
/// The pockets of the report, mm.
const POCKETS: [(f64, f64); 3] = [(20.0, 16.0), (50.0, 36.0), (110.0, 70.0)];
/// The block stands this far round its pocket.
const RIM: f64 = 10.0;

// ---- the job ------------------------------------------------------------

/// The report's part: a block with one closed pocket, its corner or its
/// middle at zero.
struct Part {
    facets: Vec<Triangle>,
    footprint: Region,
    block: (f64, f64, f64, f64),
}

const TOP: f64 = 0.0;

fn part((w, h): (f64, f64), deep: f64, corner_zero: bool) -> Part {
    let (hx, hy) = (w * 0.5, h * 0.5);
    let (cx, cy) = if corner_zero { (hx + RIM, hy + RIM) } else { (0.0, 0.0) };
    let ring = |x: f64, y: f64, z: f64| [(-x, -y), (x, -y), (x, y), (-x, y)].map(|(dx, dy)| Point3::new(cx + dx, cy + dy, z));
    let under = TOP - deep - 4.0;
    let v: Vec<Point3> = [ring(hx + RIM, hy + RIM, under), ring(hx + RIM, hy + RIM, TOP), ring(hx, hy, TOP), ring(hx, hy, TOP - deep)].concat();
    let mut facets = vec![Triangle::new(v[0], v[2], v[1]), Triangle::new(v[0], v[3], v[2]), Triangle::new(v[12], v[13], v[14]), Triangle::new(v[12], v[14], v[15])];
    for ring in 0..3 {
        for k in 0..4 {
            let (a, b) = (4 * ring + k, 4 * ring + (k + 1) % 4);
            facets.push(Triangle::new(v[a], v[b], v[b + 4]));
            facets.push(Triangle::new(v[a], v[b + 4], v[a + 4]));
        }
    }
    let block = (cx - hx - RIM, cy - hy - RIM, cx + hx + RIM, cy + hy + RIM);
    let at = |x, y| Point2::new(x, y);
    let sq = vec![at(block.0, block.1), at(block.2, block.1), at(block.2, block.3), at(block.0, block.3)];
    Part { facets, footprint: Region::new(vec![Loop::new(sq).expect("loop")]).expect("region"), block }
}

const D: f64 = 6.0;
const FEED: f64 = 800.0;

fn job(strategy: PocketStrategy, deep: f64, stepdown: f64) -> Pocket3DParams {
    Pocket3DParams {
        pass_start: Default::default(),
        tool_diameter: D,
        stepover: 2.5,
        stock_to_leave: 0.2,
        clearance_z: TOP + 20.0,
        top_z: TOP,
        bottom_z: TOP - deep,
        stepdown,
        feed: FEED,
        plunge_feed: 200.0,
        climb: true,
        strategy,
        retract_z: None,
        entry: Entry3D::Ramp,
        helix_radius: 1.0,
        optimal_load: camcraft_motion::load::DEFAULT_OPTIMAL_LOAD,
        links: Links::ROUGH3D,
    }
}

fn read(t: &Toolpath, part: &Part, d: f64) -> Reading {
    judge(t, &mut HeightMap::block(part.block, TOP), d * 0.5)
}

/// No feed goes down into stock steeper than `limit`, none straight down,
/// and no rapid meets stock.
fn faults(what: &str, t: &Toolpath, got: &Reading, limit: f64) -> Vec<String> {
    let mut bad = Vec::new();
    if got.straight > limit + 1e-3 {
        bad.push(format!("{what}: a straight feed goes down into stock at {:.1} deg; notes {:?}", got.straight, t.notes));
    }
    if got.dive > 0.05 {
        bad.push(format!("{what}: a feed straight down takes {:.2} mm of stock; notes {:?}", got.dive, t.notes));
    }
    if got.rapid > 0.05 {
        bad.push(format!("{what}: a rapid meets {:.2} mm of stock", got.rapid));
    }
    bad
}

fn cuts_floor(t: &Toolpath, z: f64) -> bool {
    t.moves.iter().any(|m| m.kind == MoveKind::Feed && (m.to.z - z).abs() < 1e-6 && (m.from.z - z).abs() < 1e-6)
}

/// The floor that the jobs of this file cut to: the pocket's, less the leave.
fn floor(deep: f64) -> f64 {
    TOP - deep
}

fn table(rows: &[(f64, f64)], what: &str, zero: bool, make: impl Fn(&Part, &Pocket3DParams) -> Result<Toolpath, GenError>) -> Vec<String> {
    let mut bad = Vec::new();
    for strategy in STRATEGIES {
        for &(deep, stepdown) in rows {
            let mut line = String::new();
            for size in POCKETS {
                // The Adaptive planner is slow in a debug build: the large
                // pocket is left out, and the middle one takes one depth.
                if strategy == PocketStrategy::Adaptive && (size.0 > 60.0 || (size.0 > 30.0 && rows.last() != Some(&(deep, stepdown)))) {
                    continue;
                }
                let pt = part(size, deep, zero);
                let name = format!("{what} {strategy:?} {deep} deep by {stepdown}, {size:?}");
                match make(&pt, &job(strategy, deep, stepdown)) {
                    Ok(t) => {
                        let got = read(&t, &pt, D);
                        line += &format!(" | {:.1} deg, dive {:.2}, helix {:.1}", got.straight, got.dive, got.helix);
                        if got.straight.max(got.helix) == 0.0 {
                            bad.push(format!("{name}: the judge saw no way down; notes {:?}", t.notes));
                        }
                        bad.extend(faults(&name, &t, &got, DEFAULT_RAMP_ANGLE));
                        if t.moves.iter().all(|m| m.to.z > floor(deep) + 0.2 + 1e-6) {
                            bad.push(format!("{name}: the floor is not reached"));
                        }
                    }
                    Err(e) => {
                        line += " | refused";
                        bad.push(format!("{name}: {e:?}"));
                    }
                }
            }
            println!("#10184 {what} {strategy:?} {deep} mm by {stepdown}{line}");
        }
    }
    bad
}

// ---- the tests ----------------------------------------------------------

/// The table of the report, with the part's middle at zero.
#[test]
fn a_ramp_with_no_angle_holds_the_default_angle_on_each_strategy() {
    let bad = table(&[(2.0, 5.0), (5.0, 5.0), (10.0, 5.0)], "middle", false, |pt, p| pocket3d(&pt.facets, &pt.footprint, p));
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// The same with the part's corner at zero: the chord from there is
/// blocked, and the ramp along the first cut stands, not a dive.
#[test]
fn a_blocked_chord_is_a_ramp_along_the_first_cut_not_a_dive() {
    let bad = table(&[(5.0, 5.0), (10.0, 5.0)], "corner", true, |pt, p| pocket3d(&pt.facets, &pt.footprint, p));
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// The level links, the pass links and the offset shells go down by the
/// same rule.
#[test]
fn each_link_holds_the_default_angle() {
    let mut bad = Vec::new();
    for (name, links) in [
        ("retract", Links { pass: Link::Retract, level: Link::Retract, ..Links::ROUGH3D }),
        ("keep down", Links { level: Link::KeepDown, ..Links::ROUGH3D }),
    ] {
        bad.extend(table(&[(10.0, 5.0)], name, false, |pt, p| pocket3d(&pt.facets, &pt.footprint, &Pocket3DParams { links, ..*p })));
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// Multi-axis rough walks the same ladder.
#[test]
fn a_multi_axis_rough_holds_the_default_angle() {
    let bad = table(&[(10.0, 5.0)], "multi-axis", false, |pt, p| multiaxis_rough(&pt.facets, &pt.footprint, p, &AxisControl::default(), None));
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// A tool that does not cut over its middle goes down by the same ramp.
#[test]
fn a_tool_that_is_not_centre_cutting_holds_the_default_angle() {
    for zero in [false, true] {
        let bad = table(&[(5.0, 5.0)], "no centre", zero, |pt, p| {
            let mut p = *p;
            p.links.approach.center_cutting = false;
            pocket3d(&pt.facets, &pt.footprint, &p)
        });
        assert!(bad.is_empty(), "{}", bad.join("\n"));
    }
}

/// Offset shells: the ramp is not proved onto a lifted shell, so a helix
/// stands in by name.
#[test]
fn offset_shells_take_a_named_helix() {
    let pt = part((50.0, 36.0), 10.0, true);
    let t = pocket3d_offset(&pt.facets, &pt.footprint, &job(PocketStrategy::OffsetRings, 10.0, 5.0)).expect("a helix stands in");
    let got = read(&t, &pt, D);
    println!("#10184 shells: {got:?} {:?}", t.notes);
    let bad = faults("shells", &t, &got, DEFAULT_RAMP_ANGLE);
    assert!(bad.is_empty(), "{}", bad.join("\n"));
    assert!(got.helix > 0.0 && t.notes.iter().any(|n| n.contains("helix entry instead")), "{:?}", t.notes);
}

/// A pass start on a lifted shell can stand a stepdown under the level: the
/// one chord, gentle to the level, went down that last drop at 18 degrees.
/// No chord there: a helix by name, or the refusal.
#[test]
fn a_lifted_shell_takes_no_chord() {
    let pt = part((160.0, 100.0), 6.0, false);
    for strategy in [PocketStrategy::Waterline, PocketStrategy::OffsetRings] {
        let p = Pocket3DParams { stock_to_leave: 0.0, helix_radius: 2.4, ..job(strategy, 6.0, 0.5) };
        let t = pocket3d_offset(&pt.facets, &pt.footprint, &p).expect("a helix stands in");
        let got = read(&t, &pt, D);
        println!("#10184 shell chord {strategy:?}: {got:?}");
        let bad = faults(&format!("shell {strategy:?}"), &t, &got, DEFAULT_RAMP_ANGLE);
        assert!(bad.is_empty(), "{}", bad.join("\n"));
        assert!(got.helix > 0.0, "{got:?}");
    }
}

/// The program ahead roughed the pocket with a larger tool; the smaller one
/// takes what is left. No feed into that stock is steeper than the ramp.
#[test]
fn rest_roughing_after_a_larger_tool_holds_the_default_angle() {
    let mut bad = Vec::new();
    for strategy in STRATEGIES {
        for zero in [false, true] {
            if zero && strategy == PocketStrategy::Adaptive {
                continue; // slow in a debug build
            }
            let pt = part((50.0, 36.0), 10.0, zero);
            let mut first = Pocket3DParams { tool_diameter: 16.0, stepover: 6.0, ..job(PocketStrategy::OffsetRings, 10.0, 5.0) };
            first.entry = Entry3D::Helix;
            first.helix_radius = 4.0;
            let ahead = pocket3d(&pt.facets, &pt.footprint, &first).expect("the first rough");
            let (x0, y0, x1, y1) = pt.block;
            let mut st = Dexel::block(x0, y0, x1, y1, TOP, 0.25).expect("block");
            for m in &ahead.moves {
                st.subtract(m, 8.0, 0.005);
            }
            let cols = Columns::of_grid(&st);
            let name = format!("rest {strategy:?} corner zero {zero}");
            match pocket3d_prev(&pt.facets, &pt.footprint, &job(strategy, 10.0, 5.0), Some(&cols)) {
                Ok(t) => {
                    let mut map = HeightMap::block(pt.block, TOP);
                    judge(&ahead, &mut map, 8.0);
                    let got = judge(&t, &mut map, D * 0.5);
                    println!("#10184 {name}: {:.1} deg, dive {:.2}, helix {:.1}; {:?}", got.straight, got.dive, got.helix, t.notes);
                    bad.extend(faults(&name, &t, &got, DEFAULT_RAMP_ANGLE));
                }
                Err(e) => bad.push(format!("{name}: {e:?}")),
            }
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// The operation's own rest passes keep their entry (#8610); its coarse
/// levels hold the angle.
#[test]
fn the_coarse_levels_of_a_rest_rough_hold_the_default_angle() {
    let pt = part((50.0, 36.0), 10.0, true);
    let (t, _) = pocket3d_with_rest(&pt.facets, &pt.footprint, &job(PocketStrategy::OffsetRings, 10.0, 5.0)).expect("rest rough");
    let got = read(&t, &pt, D);
    println!("#10184 own rest: {got:?} {:?}", t.notes);
    let bad = faults("own rest", &t, &got, DEFAULT_RAMP_ANGLE);
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// A chord that is long enough to be gentle stays one straight ramp.
#[test]
fn a_gentle_chord_stays_one_straight_ramp() {
    let pt = part((110.0, 70.0), 0.5, false);
    let mut p = job(PocketStrategy::OffsetRings, 0.5, 5.0);
    p.links.approach.plunge_height = 0.2;
    let t = pocket3d(&pt.facets, &pt.footprint, &p).expect("valid");
    let downs: Vec<_> = t.moves.iter().filter(|m| m.kind == MoveKind::Feed && m.to.z < m.from.z - 1e-6).collect();
    assert_eq!(downs.len(), 1, "one straight ramp: {downs:?}; {:?}", t.notes);
    let run = (downs[0].to.x - downs[0].from.x).hypot(downs[0].to.y - downs[0].from.y);
    let deg = (downs[0].from.z - downs[0].to.z).atan2(run).to_degrees();
    assert!(deg > 0.0 && deg <= DEFAULT_RAMP_ANGLE, "{deg}");
    assert!((downs[0].from.x, downs[0].from.y) == (0.0, 0.0), "from where the tool stands: {downs:?}");
}

/// The ramp runs at the entry's ramp feed where one is set, else at the
/// cutting feed, as in 2D Pocket.
#[test]
fn the_ramp_runs_at_the_feed_of_the_entry() {
    let pt = part((50.0, 36.0), 5.0, true);
    for (set, want) in [(0.0, FEED), (150.0, 150.0)] {
        let mut p = job(PocketStrategy::Waterline, 5.0, 5.0);
        p.links.approach.ramp_feed = set;
        let t = pocket3d(&pt.facets, &pt.footprint, &p).expect("valid");
        let got = read(&t, &pt, D);
        assert!(!got.feeds.is_empty() && got.feeds.iter().all(|f| (f - want).abs() < 1e-9), "ramp feed {set}: {:?}", got.feeds);
    }
}

/// A ramp angle that is set is ridden as it was, steeper or not.
#[test]
fn a_set_ramp_angle_is_ridden() {
    let pt = part((50.0, 36.0), 5.0, false);
    for deg in [3.0, 10.0] {
        let mut p = job(PocketStrategy::Waterline, 5.0, 5.0);
        p.links.approach.ramp_angle = deg;
        let t = pocket3d(&pt.facets, &pt.footprint, &p).expect("valid");
        let got = read(&t, &pt, D);
        assert!(got.straight <= deg + 1e-3 && got.straight > deg - 0.5 && got.dive == 0.0, "{deg}: {got:?}");
    }
}

/// A leg limit so short that no 3 deg ramp fits: a helix stands in by name.
#[test]
fn where_no_ramp_fits_a_helix_stands_in_by_name() {
    for zero in [false, true] {
        let pt = part((50.0, 36.0), 5.0, zero);
        let mut p = job(PocketStrategy::OffsetRings, 5.0, 5.0);
        p.links.approach.ramp_max_len = 0.1;
        let t = pocket3d(&pt.facets, &pt.footprint, &p).expect("the helix stands in");
        let got = read(&t, &pt, D);
        assert!(faults("helix", &t, &got, DEFAULT_RAMP_ANGLE).is_empty(), "{got:?} {:?}", t.notes);
        assert!(got.helix > 0.0 && t.notes.iter().any(|n| n.contains("helix entry instead")), "{:?}", t.notes);
        assert!(cuts_floor(&t, floor(5.0) + 0.2) || cuts_floor(&t, floor(5.0)), "the floor is cut");
    }
}

/// No ramp and no helix: refused by name, never a dive.
#[test]
fn where_neither_fits_the_operation_is_refused_by_name() {
    for (centre, why) in [(true, NO_RAMP_NO_HELIX), (false, CENTER_CUT_REFUSAL)] {
        for zero in [false, true] {
            let pt = part((7.0, 7.0), 5.0, zero);
            let mut p = job(PocketStrategy::OffsetRings, 5.0, 5.0);
            p.links.approach.ramp_max_len = 0.1;
            p.links.approach.center_cutting = centre;
            p.helix_radius = 2.0;
            let err = pocket3d(&pt.facets, &pt.footprint, &p).expect_err("refused, not plunged");
            assert!(format!("{err:?}").contains(why), "{err:?}");
        }
    }
}

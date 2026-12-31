//! #9269: the helix of a Circular vault ring beside the helix of its neighbor
//! ring. The start of the next helix at the plunge height read as one that
//! crosses the neighbor's helix, because the two share a band of depths. A
//! helix from the floor above stood in. It went over the steep last turn of
//! the helix above it and cut up to 3.3 mm with a 1.5 mm stepdown.
//!
//! Gate map (#9269): covers motion::machining2d (circular, circular_helix,
//! ladder_links).
//!
//! Provenance: the inputs of issue #9269 and our own height map; no vendor
//! material.

use camcraft_motion::cl::{MoveKind, Toolpath};
use camcraft_motion::entry::Entry3D;
use camcraft_motion::geo2d::{Loop, Point2, Region};
use camcraft_motion::links::{Link, Links};
use camcraft_motion::machining2d::{CircularParams, PassStart, circular};

const CROSSES: &str = "crosses the descent of an earlier ring";

/// The vault of the report about (0, `y`), Top Z 0: stepdown 1.5, helix radius 5.
fn report(y: f64, leave: f64, climb: bool, cw: bool) -> CircularParams {
    let mut links = Links::PLANAR;
    links.approach.plunge_height = 5.0;
    links.approach.helix_cw = cw;
    CircularParams {
        center: Point2::new(0.0, y),
        radius: 18.474,
        vault: true,
        bottom_z: -12.0,
        top_z: 0.0,
        tool_diameter: 10.0,
        stock_to_leave: leave,
        stepover: 3.0,
        stepdown: 1.5,
        clearance_z: 15.0,
        retract_z: None,
        feed: 800.0,
        plunge_feed: 200.0,
        climb,
        pass_start: PassStart::Outside,
        entry: Entry3D::Helix,
        helix_radius: 5.0,
        links,
    }
}

/// The second job of the report, found in the motion crate.
fn small() -> CircularParams {
    CircularParams {
        center: Point2::new(-9.875_682, -9.626_068),
        radius: 13.43,
        bottom_z: -10.0,
        tool_diameter: 6.0,
        stepover: 1.2,
        stepdown: 1.0,
        helix_radius: 2.4,
        ..report(0.0, 0.0, true, false)
    }
}

fn plan(p: &CircularParams) -> Result<Toolpath, String> {
    let h = p.radius + 5.0;
    let q = |x: f64, y: f64| Point2::new(p.center.x + x, p.center.y + y);
    let block = Region::new(vec![Loop::new(vec![q(-h, -h), q(h, -h), q(h, h), q(-h, h)]).unwrap()]).unwrap();
    circular(&block, p).map_err(|e| format!("{e:?}"))
}

/// The deepest bite of a feed in the solid block on a grid of `cell`. A bite
/// counts 0.02 mm inside the radius that clears the map: the samples of a pass
/// leave a thin sliver at its rim, and the next pass there does not cut it deep.
fn deepest(t: &Toolpath, p: &CircularParams, cell: f64) -> f64 {
    let (half, r) = (p.radius + 5.0, p.tool_diameter * 0.5 - 0.05);
    let n = (2.0 * half / cell) as usize;
    let mut top = vec![p.top_z; n * n];
    let mut worst = 0.0_f64;
    let span = |x: f64| (((x - r + half) / cell).floor().max(0.0) as usize)..(((x + r + half) / cell).ceil().max(0.0) as usize).min(n);
    for m in t.moves.iter().filter(|m| m.kind != MoveKind::Rapid) {
        for (a, b) in m.segments3(0.001) {
            let len = (b.x - a.x).hypot(b.y - a.y).hypot(b.z - a.z);
            let steps = (len / (cell * 0.5)).ceil().max(1.0) as usize;
            for s in 0..=steps {
                let u = s as f64 / steps as f64;
                let (px, py) = (a.x + u * (b.x - a.x) - p.center.x, a.y + u * (b.y - a.y) - p.center.y);
                let pz = a.z + u * (b.z - a.z);
                if pz >= p.top_z {
                    continue;
                }
                for j in span(py) {
                    for i in span(px) {
                        let (cx, cy) = ((i as f64 + 0.5) * cell - half, (j as f64 + 0.5) * cell - half);
                        let h = &mut top[j * n + i];
                        let away = (cx - px).hypot(cy - py);
                        if away <= r && pz < *h {
                            if away <= r - 0.02 {
                                worst = worst.max(*h - pz);
                            }
                            *h = pz;
                        }
                    }
                }
            }
        }
    }
    worst
}

/// Each job of the report cuts at most one stepdown, or is refused by name.
/// `true`: it is planned.
fn safe(label: &str, p: &CircularParams) -> bool {
    match plan(p) {
        Ok(t) => {
            let d = deepest(&t, p, 0.25);
            assert!(d > 0.9 * p.stepdown, "{label}: the path cuts the block");
            assert!(d <= p.stepdown + 1e-3, "{label}: {d:.3} mm deep; notes {:?}", t.notes);
            true
        }
        Err(why) => {
            assert!(why.contains(CROSSES), "{label}: {why:.300}");
            false
        }
    }
}

#[test]
fn a_vault_helix_beside_the_helix_of_its_neighbor_cuts_one_stepdown() {
    for y in [0.0, 10.0 / 3.0] {
        for leave in [0.0, 0.3] {
            for (climb, cw) in [(true, false), (true, true), (false, false), (false, true)] {
                safe(&format!("Y {y:.3}, leave {leave}, climb {climb}, clockwise {cw}"), &report(y, leave, climb, cw));
            }
        }
    }
    safe("the job of the motion crate", &small());
}

/// The helix of the second level started at the plunge height over a floor that
/// only the ring had cut: the core inside the ring stood up to the stock top.
/// Pitch 0 is the automatic one, which drops two helix radii in one turn.
#[test]
fn the_first_helix_of_a_vault_ring_starts_over_its_standing_core() {
    let mut planned = 0;
    for entry in [Entry3D::Plunge, Entry3D::Arc, Entry3D::Ramp] {
        for center_cutting in [true, false] {
            for (plunge_height, pitch) in [(0.0, 0.0), (0.0, 1.0), (1.0, 0.0), (1.0, 1.0)] {
                let mut p = report(0.0, 0.0, true, false);
                p.entry = entry;
                p.helix_radius = 2.5;
                p.links.transition = Some(Entry3D::Helix);
                p.links.helix_pitch = pitch;
                p.links.approach.center_cutting = center_cutting;
                p.links.approach.plunge_height = plunge_height;
                let label = format!("{entry:?}, centre-cutting {center_cutting}, plunge height {plunge_height}, pitch {pitch}");
                planned += usize::from(safe(&label, &p));
            }
        }
    }
    assert!(planned > 0, "one of the jobs is planned");
}

/// A level link that stays down starts the helix on the floor above.
#[test]
fn a_vault_helix_that_stays_down_does_not_cut_over_a_steep_turn() {
    let mut planned = 0;
    for helix in [2.0, 2.5, 3.0, 5.0] {
        for transition in [None, Some(Entry3D::Helix)] {
            let mut p = report(0.0, 0.0, true, false);
            p.helix_radius = helix;
            p.retract_z = Some(4.0);
            p.links.level = Link::KeepDown;
            p.links.transition = transition;
            p.links.helix_pitch = 1.0;
            planned += usize::from(safe(&format!("stay down, helix {helix}, then {transition:?}"), &p));
        }
    }
    assert!(planned > 0, "one of the jobs is planned");
}

/// The bite of each row, or its refusal: every row is read before one fails.
fn all_safe(rows: &[(String, CircularParams)]) {
    let (mut planned, mut deep) = (0, Vec::new());
    for (label, p) in rows {
        match plan(p) {
            Ok(t) => {
                let d = deepest(&t, p, 0.25);
                println!("{label}: {d:.3} mm at a stepdown of {} mm", p.stepdown);
                planned += 1;
                if d <= 0.9 * p.stepdown || d > p.stepdown + 1e-3 {
                    deep.push(format!("{label}: {d:.3} mm"));
                }
            }
            Err(why) => {
                println!("{label}: refused");
                assert!(why.contains(CROSSES), "{label}: {why:.300}");
            }
        }
    }
    assert!(deep.is_empty(), "deeper than one stepdown, or no cut: {deep:#?}");
    assert!(planned > 0, "one of the jobs is planned");
}

/// A low retract plane limits the start of one level, so its helix flies one
/// steep turn. The helix of the next level is not limited: it flies two flatter
/// turns, and its last turn goes over the high side of the steep one.
#[test]
fn a_vault_helix_under_a_low_retract_plane_cuts_one_stepdown() {
    let mut rows = Vec::new();
    for bottom in [-12.0, -20.0] {
        for helix in [2.0, 2.5, 3.0, 5.0] {
            for retract in [1.0, 2.0, 3.0, 4.0] {
                for level in [Link::Retract, Link::KeepDown] {
                    let mut p = report(0.0, 0.0, true, false);
                    p.bottom_z = bottom;
                    p.helix_radius = helix;
                    p.retract_z = Some(retract);
                    p.links.level = level;
                    rows.push((format!("bottom {bottom}, helix {helix}, retract {retract}, {level:?}"), p));
                }
            }
        }
    }
    all_safe(&rows);
}

/// A Helix transition with a stated pitch is flatter than the automatic pitch of
/// the Helix entry above it, and still drops more than one stepdown in a turn.
#[test]
fn a_vault_helix_with_a_flatter_pitch_than_the_one_above_cuts_one_stepdown() {
    let mut rows = Vec::new();
    for helix in [2.0, 2.5, 3.0, 5.0] {
        for pitch in [0.0, 1.0, 2.0, 3.0, 4.0] {
            for entry_pitch in [0.0, 1.0] {
                for y in [0.0, 10.0 / 3.0] {
                    let mut p = report(y, 0.0, true, false);
                    p.helix_radius = helix;
                    p.links.transition = Some(Entry3D::Helix);
                    p.links.helix_pitch = pitch;
                    p.links.approach.helix_pitch = entry_pitch;
                    rows.push((format!("Y {y:.3}, helix {helix}, entry pitch {entry_pitch}, then pitch {pitch}"), p));
                }
            }
        }
    }
    all_safe(&rows);
}

/// A tool that is not centre-cutting enters on a ramp, and flies a helix in place
/// of the plunge or arc transition. No level opened the core under that helix, and
/// it has the entry's automatic pitch.
#[test]
fn a_helix_in_place_of_a_transition_over_a_standing_core_cuts_one_stepdown() {
    let mut rows = Vec::new();
    for transition in [Entry3D::Plunge, Entry3D::Arc] {
        for start in [PassStart::Outside, PassStart::Inside] {
            for level in [Link::Clearance, Link::Retract, Link::KeepDown] {
                for helix in [2.0, 2.5, 3.0, 5.0] {
                    for plunge_height in [0.0, 1.0, 5.0] {
                        let mut p = report(0.0, 0.0, true, false);
                        p.entry = Entry3D::Ramp;
                        p.pass_start = start;
                        p.helix_radius = helix;
                        p.retract_z = Some(4.0);
                        p.links.level = level;
                        p.links.transition = Some(transition);
                        p.links.approach.center_cutting = false;
                        p.links.approach.plunge_height = plunge_height;
                        rows.push((format!("{transition:?}, {start:?}, {level:?}, helix {helix}, plunge height {plunge_height}"), p));
                    }
                }
            }
        }
    }
    all_safe(&rows);
}

/// Pass start Auto has the same rings since #9237, so the same rule reads them:
/// each entry and each transition, with the two kinds of tool.
#[test]
fn an_auto_vault_cuts_one_stepdown() {
    let mut rows = Vec::new();
    for entry in [Entry3D::Plunge, Entry3D::Ramp, Entry3D::Arc, Entry3D::Helix] {
        for transition in [None, Some(Entry3D::Plunge), Some(Entry3D::Arc), Some(Entry3D::Helix)] {
            for helix in [1.0, 2.0] {
                for level in [Link::Clearance, Link::KeepDown] {
                    for center_cutting in [true, false] {
                        let mut p = report(0.0, 0.0, true, false);
                        (p.radius, p.stepover, p.stepdown) = (20.0, 4.0, 2.0);
                        (p.entry, p.helix_radius, p.pass_start) = (entry, helix, PassStart::Auto);
                        p.links.transition = transition;
                        p.links.level = level;
                        p.links.approach.center_cutting = center_cutting;
                        rows.push((format!("Auto, {entry:?} then {transition:?}, helix {helix}, {level:?}, centre-cutting {center_cutting}"), p));
                    }
                }
            }
        }
    }
    all_safe(&rows);
}

/// The helix from the floor above would cut more than 2.1 mm in these jobs. The
/// one from the plunge height crosses the helix of a neighbor ring. A tool that
/// is not centre-cutting flies it in place of the arc, so its rings are read for
/// crossings too. One stepdown a turn passes the neighbor in the two jobs.
#[test]
fn a_crossing_helix_in_place_of_an_arc_is_not_flown_from_the_floor() {
    for stepover in [3.0, 2.0] {
        let mut p = report(0.0, 0.0, true, false);
        p.entry = Entry3D::Arc;
        p.helix_radius = 2.0;
        p.stepover = stepover;
        p.links.approach.center_cutting = false;
        p.links.approach.plunge_height = 2.0;
        assert!(safe(&format!("stepover {stepover}"), &p), "stepover {stepover}: planned");
    }
}

/// A helix over a steeper turn, or over a standing core, that needs more turns of
/// one stepdown than one helix may take is refused by name. The steep helix does not
/// stand in for it, and no path of thousands of turns is planned.
#[test]
fn a_vault_helix_that_needs_too_many_turns_is_refused_by_name() {
    let thin = |stepdown: f64, bottom: f64, entry: Entry3D, transition: Entry3D| {
        let mut p = report(0.0, 0.0, true, false);
        (p.radius, p.stepover, p.helix_radius) = (12.0, 4.5, 2.0);
        (p.stepdown, p.bottom_z, p.entry) = (stepdown, bottom, entry);
        p.links.transition = Some(transition);
        p
    };
    let mut steep = thin(0.004, -0.02, Entry3D::Helix, Entry3D::Helix);
    steep.links.helix_pitch = 3.0;
    let mut stand_in = thin(0.001, -0.005, Entry3D::Arc, Entry3D::Plunge);
    stand_in.links.approach.center_cutting = false;
    let mut core = thin(0.000_05, -0.000_15, Entry3D::Ramp, Entry3D::Plunge);
    core.links.approach.center_cutting = false;
    for (label, p) in [("steep", steep), ("stand-in", stand_in), ("core", core)] {
        let why = match plan(&p) {
            Ok(t) => format!("planned with {} moves", t.moves.len()),
            Err(why) => why,
        };
        assert!(why.contains("the helix needs too many turns"), "{label}: {why:.300}");
    }
}

/// With plunge height 0 the start over the standing core is the only lift. Such a
/// helix is read for crossings too, and it gets the try with one turn more.
#[test]
fn a_vault_helix_with_plunge_height_0_cuts_one_stepdown() {
    let mut rows = Vec::new();
    for start in [PassStart::Outside, PassStart::Inside, PassStart::Auto] {
        for entry in [Entry3D::Plunge, Entry3D::Arc, Entry3D::Ramp] {
            for helix in [2.0, 3.0, 4.0, 5.0] {
                for stepover in [2.0, 3.0] {
                    let mut p = report(0.0, 0.0, true, false);
                    (p.pass_start, p.entry, p.helix_radius, p.stepover) = (start, entry, helix, stepover);
                    p.links.transition = Some(Entry3D::Helix);
                    p.links.approach.plunge_height = 0.0;
                    rows.push((format!("{start:?}, {entry:?}, helix {helix}, stepover {stepover}, no plunge height"), p));
                }
            }
        }
    }
    all_safe(&rows);
}

/// The two entries of such a tool about the centers of the report.
#[test]
fn a_helix_in_place_of_an_arc_or_a_plunge_cuts_one_stepdown() {
    for entry in [Entry3D::Plunge, Entry3D::Arc] {
        for y in [0.0, 10.0 / 3.0] {
            for leave in [0.0, 0.3] {
                let mut p = report(y, leave, true, false);
                p.entry = entry;
                p.links.approach.center_cutting = false;
                safe(&format!("{entry:?}, Y {y:.3}, leave {leave}"), &p);
            }
        }
    }
}

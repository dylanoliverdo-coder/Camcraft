//! #9310: the helixes of a Circular vault with Pass start Outside under stock
//! over Top Z. The levels of that stock and of the bowl are not equal steps, so
//! two helixes on one circle had different slopes, and a turn cut up to 4.79 mm
//! with a 3 mm stepdown. The rule of #9269 for a helix over a steeper turn
//! repairs these jobs too. No pin of #9269 has stock over Top Z.
//!
//! Gate map (#9310): covers motion::machining2d (circular, circular_levels,
//! ladder_lift, vault_helix).
//!
//! Provenance: our own jobs and our own height map; no vendor material.

use camcraft_motion::cl::{MoveKind, Toolpath};
use camcraft_motion::entry::Entry3D;
use camcraft_motion::geo2d::{Loop, Point2, Region};
use camcraft_motion::links::{Link, Links};
use camcraft_motion::machining2d::{CircularParams, PassStart, circular};

const R_TOOL: f64 = 5.0;
/// Half the side of the block about the center (0, 0).
const HALF: f64 = 23.0;

/// A vault of radius 20 from Z0 to Z-12 in a block with its top at `over`.
fn vault(step: f64, over: f64, helix: f64, level: Link, pitch: f64) -> CircularParams {
    let mut links = Links { level, ..Links::PLANAR };
    links.approach.plunge_height = 5.0;
    links.approach.stock_top = Some(over);
    links.approach.material_top = Some(over);
    links.approach.helix_pitch = pitch;
    CircularParams {
        center: Point2::new(0.0, 0.0),
        radius: 20.0,
        vault: true,
        bottom_z: -12.0,
        top_z: 0.0,
        tool_diameter: 2.0 * R_TOOL,
        stock_to_leave: 0.0,
        stepover: 4.0,
        stepdown: step,
        clearance_z: 15.0,
        retract_z: Some(over + 1.0),
        feed: 800.0,
        plunge_feed: 200.0,
        climb: true,
        pass_start: PassStart::Outside,
        entry: Entry3D::Helix,
        helix_radius: helix,
        links,
    }
}

fn path(p: &CircularParams) -> Result<Toolpath, String> {
    let q = Point2::new;
    let block = Region::new(vec![Loop::new(vec![q(-HALF, -HALF), q(HALF, -HALF), q(HALF, HALF), q(-HALF, HALF)]).unwrap()]).unwrap();
    circular(&block, p).map_err(|e| format!("{e:?}"))
}

/// The deepest bite of a feed in the solid block, on a 0.25 mm grid. The tool
/// removes with its full radius. A bite counts when the cell is 0.07 mm inside
/// it, from the height that the cell had before the rim came: a cell that only
/// the edge of the tool touches is no bite, and the rim hides none.
fn deepest(t: &Toolpath, top0: f64) -> f64 {
    let cell = 0.25;
    let n = (2.0 * HALF / cell) as usize;
    // Each cell: its height, the height before the tool came, and the step at
    // which the tool was last over it.
    let mut cells = vec![(top0, top0, 0_usize); n * n];
    let (mut worst, mut now) = (0.0_f64, 1_usize);
    let span = |x: f64| (((x - R_TOOL + HALF) / cell).floor().max(0.0) as usize)..(((x + R_TOOL + HALF) / cell).ceil().max(0.0) as usize).min(n);
    for m in &t.moves {
        now += 1;
        if m.kind == MoveKind::Rapid {
            continue;
        }
        for (a, b) in m.segments3(0.002) {
            let len = (b.x - a.x).hypot(b.y - a.y).hypot(b.z - a.z);
            let steps = (len / 0.1).ceil().max(1.0) as usize;
            for s in 1..=steps {
                now += 1;
                let u = s as f64 / steps as f64;
                let (px, py, pz) = (a.x + u * (b.x - a.x), a.y + u * (b.y - a.y), a.z + u * (b.z - a.z));
                if pz >= top0 {
                    continue;
                }
                for j in span(py) {
                    for i in span(px) {
                        let (cx, cy) = ((i as f64 + 0.5) * cell - HALF, (j as f64 + 0.5) * cell - HALF);
                        let off = (cx - px).hypot(cy - py);
                        if off > R_TOOL {
                            continue;
                        }
                        let (h, before, seen) = &mut cells[j * n + i];
                        if *seen + 2 < now {
                            *before = *h;
                        }
                        *seen = now;
                        *h = h.min(pz);
                        if off <= R_TOOL - 0.07 {
                            worst = worst.max(*before - pz);
                            *before = *h;
                        }
                    }
                }
            }
        }
    }
    worst
}

/// Stepdown, stock over Top Z, helix radius, level link, typed pitch, and the
/// depth before the rule of #9269.
const JOBS: [(f64, f64, f64, Link, f64, f64); 10] = [
    (3.0, 3.0, 4.0, Link::KeepDown, 0.0, 4.792),
    (3.0, 5.0, 4.0, Link::KeepDown, 0.0, 4.194),
    (3.0, 5.0, 3.0, Link::Retract, 0.0, 3.882),
    (2.0, 2.0, 4.0, Link::KeepDown, 0.0, 3.194),
    (2.0, 2.0, 2.5, Link::Retract, 0.0, 2.656),
    (2.0, 5.0, 3.0, Link::KeepDown, 5.0, 2.739),
    (2.0, 5.0, 3.0, Link::Retract, 0.0, 3.223),
    (1.5, 3.0, 4.0, Link::KeepDown, 0.0, 2.486),
    (1.5, 3.0, 3.0, Link::Retract, 0.0, 2.595),
    (1.5, 0.5, 3.0, Link::Retract, 5.0, 2.061),
];

/// The jobs that are refused or cut deeper than one stepdown.
fn wrong(jobs: &[(String, CircularParams, f64)]) -> Vec<String> {
    let mut wrong = Vec::new();
    for (label, p, over) in jobs {
        match path(p).map(|t| deepest(&t, *over)) {
            Ok(d) if d > 0.9 * p.stepdown && d <= p.stepdown + 1e-3 => {}
            Ok(d) => wrong.push(format!("{label}: {d:.3} mm deep")),
            Err(why) => wrong.push(format!("{label}: {why:.200}")),
        }
    }
    wrong
}

#[test]
fn a_vault_helix_under_stock_over_top_z_cuts_one_stepdown() {
    let jobs = JOBS.map(|(step, over, helix, level, pitch, before)| {
        let label = format!("stepdown {step}, stock {over} over, helix {helix}, {level:?}, pitch {pitch} (was {before})");
        (label, vault(step, over, helix, level, pitch), over)
    });
    let wrong = wrong(&jobs);
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// A helix stands in for an Arc when the tool is not centre-cutting, and a Helix
/// transition goes over the core that a Plunge entry left (4.570 mm deep before).
/// The Arc at stepdown 2 is refused by name, and a path of one stepdown is right
/// for it too.
#[test]
fn a_helix_after_another_entry_under_stock_over_top_z_cuts_one_stepdown() {
    let mut jobs = Vec::new();
    for (step, over) in [(3.0, 3.0), (2.0, 2.0), (1.5, 3.0)] {
        let mut arc = vault(step, over, 4.0, Link::KeepDown, 5.0);
        arc.entry = Entry3D::Arc;
        arc.links.approach.center_cutting = false;
        jobs.push((format!("Arc, stepdown {step}"), arc, over));
    }
    let mut plunge = vault(3.0, 3.0, 4.0, Link::KeepDown, 5.0);
    plunge.entry = Entry3D::Plunge;
    plunge.links.transition = Some(Entry3D::Helix);
    plunge.links.helix_pitch = 5.0;
    jobs.push(("Plunge, then Helix".into(), plunge, 3.0));
    let mut wrong = wrong(&jobs);
    wrong.retain(|w| !(w.starts_with("Arc, stepdown 2:") && w.contains("crosses the descent of an earlier ring")));
    assert!(wrong.is_empty(), "{wrong:#?}");
}

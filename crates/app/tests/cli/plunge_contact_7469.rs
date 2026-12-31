//! The second reading of #7469: how much stock stands under the tool when
//! the job of the issue feeds straight down, computed without law (d4).
//!
//! The path of the refused operation is replayed here on a grid of cells
//! under the tool disc. A cell is cut when the centre line of an earlier
//! move, clipped to the part of it that is as deep as the read, comes
//! within the tool radius. Nothing of `camcraft_sim::verify` computes the
//! area: not its rest model, not its footprint samples, not its facets.
//! The law's verdict is only compared with the result.
//!
//! Provenance: the distance of a point to a segment and to a circular arc
//! (plane geometry, textbook material), on the job of the published issue.

use camcraft_app::cl::{ArcPlane, Move, MoveKind};
use camcraft_app::commands::{GenerateOperation, History};
use camcraft_app::geo2d::Point2;
use camcraft_app::geometry::Point3;
use camcraft_app::model;
use camcraft_app::project;
use camcraft_app::verify::Warning;
use camcraft_app::world::new_world;

use super::{fixture_text, tmp};

/// EM-0800-4FL of the fixture.
const TOOL_R: f64 = 4.0;
/// The box stock of the fixture: half its length, half its width, its top.
const STOCK: [f64; 3] = [52.25, 49.0, 10.0];
/// A tip that is not more than this over the end of the descent counts as
/// deep: float dust only. So a helix clears the read at its landing point.
const DUST: f64 = 1e-6;

/// The part of the move, as two shares of its length, whose tip is at `z`
/// or deeper. The tip's height changes evenly along a line and a helix.
fn deep_part(m: &Move, z: f64) -> Option<(f64, f64)> {
    let (a, b) = (m.from.z, m.to.z);
    match (a <= z, b <= z) {
        (true, true) => Some((0.0, 1.0)),
        (false, false) => None,
        (false, true) => Some(((a - z) / (a - b), 1.0)),
        (true, false) => Some((0.0, (z - a) / (b - a))),
    }
}

/// How far `q` is from the centre line of `m` between the shares `s` and `e`.
fn distance(m: &Move, (s, e): (f64, f64), q: [f64; 2]) -> f64 {
    let far = |x: f64, y: f64| (q[0] - x).hypot(q[1] - y);
    let Some(arc) = m.arc else {
        let (dx, dy) = (m.to.x - m.from.x, m.to.y - m.from.y);
        let l2 = dx * dx + dy * dy;
        let t = if l2 > 0.0 { ((q[0] - m.from.x) * dx + (q[1] - m.from.y) * dy) / l2 } else { s };
        let t = t.clamp(s, e);
        return far(m.from.x + t * dx, m.from.y + t * dy);
    };
    assert_eq!(arc.plane, ArcPlane::Xy, "the job has arcs in XY only");
    let tau = std::f64::consts::TAU;
    let (cx, cy) = (arc.center.x, arc.center.y);
    let r = (m.from.x - cx).hypot(m.from.y - cy);
    let turn = if arc.ccw { 1.0 } else { -1.0 };
    let angle = |x: f64, y: f64| (y - cy).atan2(x - cx);
    let a0 = angle(m.from.x, m.from.y);
    // The angle from the start of the arc, in its direction, 0 to a turn.
    let after = |a: f64| (turn * (a - a0)).rem_euclid(tau);
    let sweep = match after(angle(m.to.x, m.to.y)) {
        w if w < 1e-9 => tau,
        w => w,
    };
    let share = after(angle(q[0], q[1])) / sweep;
    if (s..=e).contains(&share) {
        return (far(cx, cy) - r).abs();
    }
    let end = |t: f64| {
        let a = a0 + turn * t * sweep;
        far(cx + r * a.cos(), cy + r * a.sin())
    };
    end(s).min(end(e))
}

/// The area (mm2) of the stock under the tool disc at the end of move `at`,
/// after the moves before `upto`, on cells of `pitch`. Each earlier move
/// counts as a cut, a rapid too: that can only make the area smaller.
fn contact(moves: &[Move], at: usize, upto: usize, pitch: f64) -> f64 {
    let tip = moves[at].to;
    let z = tip.z + DUST;
    if z >= STOCK[2] {
        return 0.0;
    }
    let cuts: Vec<_> = moves[..upto].iter().filter_map(|m| deep_part(m, z).map(|part| (m, part))).collect();
    let n = (TOOL_R / pitch).ceil() as i32;
    let mut cells = 0u32;
    for i in -n..n {
        for j in -n..n {
            let (dx, dy) = ((f64::from(i) + 0.5) * pitch, (f64::from(j) + 0.5) * pitch);
            let q = [tip.x + dx, tip.y + dy];
            let in_stock = q[0].abs() < STOCK[0] && q[1].abs() < STOCK[1];
            if dx.hypot(dy) < TOOL_R && in_stock && !cuts.iter().any(|(m, part)| distance(m, *part, q) <= TOOL_R) {
                cells += 1;
            }
        }
    }
    f64::from(cells) * pitch * pitch
}

/// Does the move feed straight down?
fn feeds_down(m: &Move) -> bool {
    m.kind != MoveKind::Rapid && m.arc.is_none() && m.to.z < m.from.z && m.from.x == m.to.x && m.from.y == m.to.y
}

/// The path and the warnings that the job of the issue generates.
fn generated() -> (Vec<Move>, Vec<Warning>) {
    let file = tmp("second-reading", "camproj");
    std::fs::write(&file, fixture_text()).expect("write the project copy");
    let world = new_world();
    let read = project::load(&world, &file);
    let _ = std::fs::remove_file(&file);
    read.expect("the fixture loads");
    History::default().execute(&world, GenerateOperation::new(&world, "P").expect("the job generates"));
    let op = model::find_by_name(&world, "P").expect("the operation");
    let made = model::toolpath_of(&world, &op).expect("a held path is stored with its warnings");
    (made.path.moves, made.warnings)
}

#[test]
fn a_second_reading_finds_the_stock_under_the_plunge_of_7469() {
    let (moves, warnings) = generated();
    let downs: Vec<usize> = (0..moves.len()).filter(|&i| feeds_down(&moves[i])).collect();
    let [at] = downs[..] else { panic!("the job has one straight feed down, got {downs:?}") };
    let tip = moves[at].to;
    let place = format!("X{:.3} Y{:.3} Z{:.3}", tip.x, tip.y, tip.z);
    assert_eq!(place, "X32.885 Y8.540 Z6.500", "the place of the issue");
    // The issue read 3.88 mm2 and 3.806875 mm2 at these two pitches, and
    // not less than 3.3268 mm2 with each earlier move counted at full depth.
    let (coarse, fine) = (contact(&moves, at, at, 0.05), contact(&moves, at, at, 0.025));
    eprintln!("stock under the plunge: {coarse:.6} mm2 at 0.05 mm, {fine:.6} mm2 at 0.025 mm");
    for area in [coarse, fine] {
        assert!((area - 3.85).abs() < 0.15, "the stock under the plunge: {area} mm2");
    }
    // The descent itself cuts that stock: the same read after it has none.
    assert_eq!(contact(&moves, at, at + 1, 0.05), 0.0, "after the descent");
    // The law, which computed none of this, convicts this move and no other.
    let held: Vec<_> = warnings.iter().filter(|w| matches!(w, Warning::CenterCutPlunge { .. })).collect();
    assert_eq!(held, [&Warning::CenterCutPlunge { at }], "the law and the second reading name one move");
}

/// The reading itself, on cuts whose remaining area is known exactly.
#[test]
fn the_second_reading_gives_the_known_area_after_simple_cuts() {
    let p = Point3::new;
    let line = |a: Point3, b: Point3| Move::new(MoveKind::Feed, a, b, Some(1.0));
    let turn = |a: Point3, b: Point3| line(a, b).with_arc(Point2::new(0.0, 0.0), true);
    let under = |cuts: &[Move], x: f64, y: f64| {
        let moves = [cuts, &[Move::new(MoveKind::Plunge, p(x, y, 12.0), p(x, y, 5.0), Some(1.0))]].concat();
        contact(&moves, cuts.len(), cuts.len(), 0.05)
    };
    let disc = std::f64::consts::PI * TOOL_R * TOOL_R;
    let near = |area: f64, want: f64, what: &str| assert!((area - want).abs() < 0.1, "{what}: {area} mm2, want {want}");
    near(under(&[], 0.0, 0.0), disc, "no cut");
    near(under(&[], STOCK[0], 0.0), disc / 2.0, "half of the disc is off the stock");
    let slot = |z: f64| [line(p(-20.0, 0.0, z), p(20.0, 0.0, z))];
    near(under(&slot(5.0), 0.0, 0.0), 0.0, "in the slot");
    near(under(&slot(5.0), 0.0, TOOL_R), disc / 2.0, "on the wall of the slot");
    near(under(&slot(5.5), 0.0, 0.0), disc, "a slot that is not deep enough");
    // A ramp from Z15 to Z-5 is at Z5 in its middle, X0.
    let ramp = [line(p(-20.0, 0.0, 15.0), p(20.0, 0.0, -5.0))];
    near(under(&ramp, 10.0, 0.0), 0.0, "the deep half of a ramp");
    near(under(&ramp, -10.0, 0.0), disc, "the high half of a ramp");
    // The upper half circle of radius 10, flat, and as a helix down to Z5.
    let (flat, helix) = (turn(p(10.0, 0.0, 5.0), p(-10.0, 0.0, 5.0)), turn(p(10.0, 0.0, 12.0), p(-10.0, 0.0, 5.0)));
    near(under(&[flat], 0.0, 10.0), 0.0, "on a flat arc");
    near(under(&[flat], 0.0, 0.0), disc, "at the centre of a flat arc");
    near(under(&[flat], 0.0, -10.0), disc, "on the half of the circle that is not cut");
    near(under(&[helix], -10.0, 0.0), 0.0, "where a helix lands");
    near(under(&[helix], 0.0, 10.0), disc, "where a helix is still high");
}

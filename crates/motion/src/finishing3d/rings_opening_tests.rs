//! #5696: an opening the ring ladder rides is column-trimmed whatever
//! the caller asked of the trim. Driven inside the crate, on the
//! untrimmed ladder the 5-axis swarf keeps
//! (`emit_rings_with_trim(.., false)`): there the trim of an opening is
//! the only guard between a ring and a canopy.
//! Fixture: made-up - a 40 x 30 x 10 block with a pocket 20 x 12, 8
//! deep, and a skin over the +X half of the pocket's mouth.

use crate::cl::{MoveKind, PathBuilder};
use crate::geometry::{Point3, Triangle};

use super::ladder::levels;
use super::params::{dirs, Finish3DParams, FinishPattern, GapLink};

const R: f64 = 3.0;
const TOP: f64 = 10.0;
const FLOOR: f64 = 2.0;
/// The pocket's outline, and where the lid over its +X half begins.
const POCKET: ((f64, f64), (f64, f64)) = ((10.0, 30.0), (9.0, 21.0));
const LID_X: f64 = 20.0;

fn p3(x: f64, y: f64, z: f64) -> Point3 {
    Point3::new(x, y, z)
}

fn quad(out: &mut Vec<Triangle>, p: [Point3; 4]) {
    out.push(Triangle::new(p[0], p[1], p[2]));
    out.push(Triangle::new(p[0], p[2], p[3]));
}

/// The block as a closed shell: its top round the pocket, its bottom,
/// its four sides, the pocket's floor and walls; then the lid.
fn half_lidded_pocket() -> Vec<Triangle> {
    let ((px0, px1), (py0, py1)) = POCKET;
    let (xs, ys) = ([0.0, px0, px1, 40.0], [0.0, py0, py1, 30.0]);
    let h = |i: usize, j: usize| if i == 1 && j == 1 { FLOOR } else { TOP };
    let mut f = Vec::new();
    for j in 0..3 {
        for i in 0..3 {
            let (x0, x1, y0, y1, z) = (xs[i], xs[i + 1], ys[j], ys[j + 1], h(i, j));
            quad(&mut f, [p3(x0, y0, z), p3(x1, y0, z), p3(x1, y1, z), p3(x0, y1, z)]);
            quad(&mut f, [p3(x0, y0, 0.0), p3(x0, y1, 0.0), p3(x1, y1, 0.0), p3(x1, y0, 0.0)]);
            // A wall wherever the cell beside this one, or the outside, stands lower.
            let low = |di: isize, dj: isize| {
                let (a, b) = (i as isize + di, j as isize + dj);
                if (0..3).contains(&a) && (0..3).contains(&b) { h(a as usize, b as usize) } else { 0.0 }
            };
            let sides = [
                (low(-1, 0), p3(x0, y1, 0.0), p3(x0, y0, 0.0)),
                (low(1, 0), p3(x1, y0, 0.0), p3(x1, y1, 0.0)),
                (low(0, -1), p3(x0, y0, 0.0), p3(x1, y0, 0.0)),
                (low(0, 1), p3(x1, y1, 0.0), p3(x0, y1, 0.0)),
            ];
            for (lo, a, b) in sides {
                if lo < z {
                    quad(&mut f, [p3(a.x, a.y, lo), p3(b.x, b.y, lo), p3(b.x, b.y, z), p3(a.x, a.y, z)]);
                }
            }
        }
    }
    quad(&mut f, [p3(LID_X, py0, TOP), p3(px1, py0, TOP), p3(px1, py1, TOP), p3(LID_X, py1, TOP)]);
    f
}

fn params() -> Finish3DParams {
    Finish3DParams {
        gap_link: GapLink::Jump,
        pattern: FinishPattern::Waterline,
        stepover: None,
        tool_diameter: 2.0 * R,
        tolerance: 0.05,
        chord_tolerance: None,
        clearance_z: 20.0,
        retract_z: None,
        top_z: TOP,
        bottom_z: FLOOR,
        feed: 500.0,
        plunge_feed: 100.0,
        climb: true,
        ramp: false,
        min_step: None,
        ramp_angle: 45.0,
        entry_ramp: false,
        steep_stepover: None,
        pencil_reference: None,
        waterlines: true,
    }
}

/// The lid's edge stands at X 20, so a ball center past X 17 has the
/// lid within its radius overhead. With the trim off the outer rings
/// keep their canopies, as the swarf wants them; the pocket's ring is
/// cut back to its open half all the same.
#[test]
fn a_pocket_half_under_a_lid_is_ridden_on_its_open_half_with_the_trim_off() {
    let (facets, p) = (half_lidded_pocket(), params());
    let zs = levels(&p, R, &facets).expect("levels");
    let ds = dirs(R, p.tolerance);
    let mut b = PathBuilder::approached(p3(0.0, 0.0, p.clearance_z));
    let mut last = None;
    let any = super::rings::emit_rings_seamed(&mut b, &p, &facets, &zs, &ds, &mut last, false, None, None);
    assert!(matches!(any, Ok(true)), "{any:?}");
    let ((px0, px1), (py0, py1)) = POCKET;
    let inside = |q: &Point3| q.x > px0 && q.x < px1 && q.y > py0 && q.y < py1;
    let rings: Vec<_> = b.moves().iter().filter(|m| m.kind == MoveKind::Feed && inside(&m.from) && inside(&m.to)).collect();
    assert!(rings.iter().any(|m| m.to.x < LID_X - R - 1.0), "no ring on the open half of the pocket");
    let under = rings.iter().filter(|m| m.from.x.max(m.to.x) > LID_X - R + 0.2).count();
    assert_eq!(under, 0, "{under} ring moves run under the lid");
}

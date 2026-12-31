//! #9231: the helixes of a Circular vault with a set Pass start, about a
//! center that is not on the 1e-6 mm lattice. The turns of a helix closed on
//! two near points, so the helix of the next level read as one that crosses
//! the helix above it. It was fed straight down to the steep floor of that
//! helix, and the next turn cut up to 3.6 mm with a 3 mm stepdown.
//!
//! Gate map (#9231): covers motion::machining2d (circular, descent),
//! motion::entry (helix_closed).
//!
//! Provenance: the inputs of issue #9231 and our own height map; no vendor
//! material.

use camcraft_motion::cl::{MoveKind, Toolpath};
use camcraft_motion::entry::Entry3D;
use camcraft_motion::geo2d::{Loop, Point2, Region};
use camcraft_motion::links::Links;
use camcraft_motion::machining2d::{CircularParams, PassStart, circular};

const R_TOOL: f64 = 5.0;
/// Half the side of the block about the center.
const HALF: f64 = 25.0;
/// (stepdown, Bottom Z) with Top Z 0.
const DEPTHS: [(f64, f64); 4] = [(2.0, -12.0), (3.0, -12.0), (3.0, -18.0), (4.0, -18.0)];

fn vault(center: Point2, order: PassStart, helix: f64, (step, bottom): (f64, f64)) -> CircularParams {
    let mut links = Links::PLANAR;
    links.approach.plunge_height = 5.0;
    CircularParams {
        center,
        radius: 20.0,
        vault: true,
        bottom_z: bottom,
        top_z: 0.0,
        tool_diameter: 2.0 * R_TOOL,
        stock_to_leave: 0.0,
        stepover: 4.0,
        stepdown: step,
        clearance_z: 15.0,
        retract_z: None,
        feed: 800.0,
        plunge_feed: 200.0,
        climb: true,
        pass_start: order,
        entry: Entry3D::Helix,
        helix_radius: helix,
        links,
    }
}

fn block(c: Point2) -> Region {
    let q = |x: f64, y: f64| Point2::new(c.x + x, c.y + y);
    Region::new(vec![Loop::new(vec![q(-HALF, -HALF), q(HALF, -HALF), q(HALF, HALF), q(-HALF, HALF)]).unwrap()]).unwrap()
}

/// The deepest bite of a feed in the solid block, 0.05 mm inside the tool
/// radius on a 0.25 mm grid.
fn deepest(t: &Toolpath, c: Point2) -> f64 {
    let (cell, r) = (0.25, R_TOOL - 0.05);
    let n = (2.0 * HALF / cell) as usize;
    let mut top = vec![0.0_f64; n * n];
    let mut worst = 0.0_f64;
    let span = |x: f64| (((x - r + HALF) / cell).floor().max(0.0) as usize)..(((x + r + HALF) / cell).ceil().max(0.0) as usize).min(n);
    for m in t.moves.iter().filter(|m| m.kind != MoveKind::Rapid) {
        for (a, b) in m.segments3(0.001) {
            let len = (b.x - a.x).hypot(b.y - a.y).hypot(b.z - a.z);
            let steps = (len / (cell * 0.5)).ceil().max(1.0) as usize;
            for s in 0..=steps {
                let u = s as f64 / steps as f64;
                let (px, py, pz) = (a.x + u * (b.x - a.x) - c.x, a.y + u * (b.y - a.y) - c.y, a.z + u * (b.z - a.z));
                for j in span(py) {
                    for i in span(px) {
                        let (cx, cy) = ((i as f64 + 0.5) * cell - HALF, (j as f64 + 0.5) * cell - HALF);
                        let h = &mut top[j * n + i];
                        if (cx - px).powi(2) + (cy - py).powi(2) <= r * r && pz < *h {
                            worst = worst.max(*h - pz);
                            *h = pz;
                        }
                    }
                }
            }
        }
    }
    worst
}

/// The jobs of `order` about `c` that are refused, as (helix radius, stepdown,
/// Bottom Z). Each other job cuts at most one stepdown.
fn refused(c: Point2, order: PassStart) -> Vec<(f64, f64, f64)> {
    let mut out = Vec::new();
    for helix in [2.0, 2.5, 3.0, 4.0] {
        for (step, bottom) in DEPTHS {
            let label = format!("center {c:?}, {order:?}, helix {helix}, stepdown {step}, bottom {bottom}");
            match circular(&block(c), &vault(c, order, helix, (step, bottom))) {
                Ok(t) => {
                    let d = deepest(&t, c);
                    assert!(d > 1.0, "{label}: the path cuts the block");
                    assert!(d <= step + 1e-3, "{label}: {d:.3} mm deep; notes {:?}", t.notes);
                }
                Err(why) => {
                    let why = format!("{why:?}");
                    assert!(why.contains("crosses the descent of an earlier ring"), "{label}: {why:.300}");
                    out.push((helix, step, bottom));
                }
            }
        }
    }
    out
}

#[test]
fn each_vault_helix_about_a_center_off_the_lattice_cuts_one_stepdown() {
    // Seven of the jobs about Y 10/3 with Pass start Outside were the deep ones.
    // The first refusal is not there about Y 0: the start of the inner ring is
    // 0.33 nm off the reach of its tangent helix, so that ring enters on a
    // ramp, and the ramp crosses the helix of the ring around it.
    let y = Point2::new(0.0, 10.0 / 3.0);
    let both_off = Point2::new(1.0 / 3.0, 1.0 / 7.0);
    // Two more were refused before #9269: (3, 2, -12) of the first list and
    // (3, 3, -12) of the last one. They cut one stepdown now. The limit of one
    // stepdown a turn over a steeper turn also moves the depth at which two
    // rings meet: (3, 3, -18) of the first list and (4, 2, -12), (4, 3, -12) of
    // the second one are planned now. (3, 4, -18) and (4, 2, -12) of the first
    // list are refused now.
    let got = [refused(y, PassStart::Outside), refused(y, PassStart::Inside), refused(both_off, PassStart::Outside)];
    let want = [
        vec![(3.0, 4.0, -18.0), (4.0, 2.0, -12.0), (4.0, 3.0, -12.0), (4.0, 3.0, -18.0)],
        vec![(3.0, 3.0, -12.0), (3.0, 3.0, -18.0), (4.0, 4.0, -18.0)],
        vec![(2.5, 4.0, -18.0), (4.0, 2.0, -12.0)],
    ];
    assert_eq!(got, want);
}

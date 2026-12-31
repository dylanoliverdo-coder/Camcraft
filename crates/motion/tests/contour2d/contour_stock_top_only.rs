//! #9133: the bore side of a 2D Contour under stock over Top Z that only
//! `stock_top` states (the application leaves `material_top` empty where that
//! stock is not higher than the plunge height). The Arc transition into a
//! column that no level opened, and the straight Ramp chord across the core,
//! read the top of the stock as Top Z and cut deeper than one stepdown.
//!
//! The grid of `contour_blend_ramp` is coarse (0.25 mm) on purpose: a fine
//! grid moves the tool in steps thinner than the rim that it leaves out, and
//! reads none of the deep arcs.
//!
//! Gate map: covers camcraft_motion::machining2d (contour_bore,
//! contour_bore_chord, contour_entry_arc).
//! Provenance: the inputs of issue #9133 and of the review of pull request
//! #9064, our own shapes; no vendor material.

use camcraft_motion::entry::Entry3D;
use camcraft_motion::geo2d::Region;
use camcraft_motion::links::{Link, Links};
use camcraft_motion::machining2d::{ContourParams, Lead, Side, contour};

use super::contour_blend_arc::arc_params;
use super::contour_blend_ramp::{deepest_under, params, ring};

const ZIGZAG: [(f64, f64); 8] =
    [(-22.0, -12.0), (-6.0, -20.0), (6.0, -8.0), (22.0, -16.0), (22.0, 6.0), (6.0, 14.0), (-6.0, 4.0), (-22.0, 12.0)];
const ELL: [(f64, f64); 6] = [(-22.0, -22.0), (22.0, -22.0), (22.0, 0.0), (0.0, 0.0), (0.0, 22.0), (-22.0, 22.0)];
const VEE: [(f64, f64); 5] = [(-20.0, -20.0), (20.0, -20.0), (20.0, 20.0), (0.0, -5.0), (-20.0, 20.0)];
const SQUARE: [(f64, f64); 4] = [(-30.0, -30.0), (30.0, -30.0), (30.0, 30.0), (-30.0, 30.0)];

fn turned(pts: &[(f64, f64)], deg: f64) -> Region {
    let (s, c) = deg.to_radians().sin_cos();
    let pts: Vec<_> = pts.iter().map(|&(x, y)| (x * c - y * s, x * s + y * c)).collect();
    Region::new(vec![ring(&pts)]).expect("shape")
}

/// One stepdown at most below Top Z, with stock `carried` mm over it: as the
/// application states it, and with `material_top` stated too.
fn assert_one_stepdown(what: &str, region: &Region, p: &ContourParams, carried: f64) {
    for material_top in [None, Some(p.top_z + carried)] {
        let mut p = p.clone();
        p.links.approach.stock_top = Some(p.top_z + carried);
        p.links.approach.material_top = material_top;
        let t = contour(region, &p).expect("a legal contour");
        assert!(t.is_chained() && t.all_finite(), "{what}");
        let deep = deepest_under(&t, carried);
        assert!(deep > 0.5 * p.stepdown, "{what}: the measure must see the cut ({deep:.3})");
        assert!(deep <= p.stepdown + 1e-6, "{what}, material_top {material_top:?}: {deep:.3} mm, stepdown {}; {:?}", p.stepdown, t.notes);
    }
}

/// `(count, height)` of the tabs.
type Tabs = (u32, f64);
/// Name, shape, turn, stepdown, Bottom Z, Blend turns, equal steps, tabs,
/// climb, stock to leave.
type Row<'a> = (&'a str, &'a [(f64, f64)], f64, f64, f64, bool, bool, Tabs, bool, f64);

#[test]
fn the_arc_transition_into_a_new_column_steps_down_from_the_top_of_the_stock() {
    let star: Vec<(f64, f64)> = (0..10)
        .map(|k| {
            let (s, c) = (f64::from(k) * 36.0).to_radians().sin_cos();
            let r = if k % 2 == 0 { 26.0 } else { 14.0 };
            (r * c, r * s)
        })
        .collect();
    let rows: [Row; 7] = [
        ("zigzag 4", &ZIGZAG, 0.0, 4.0, 28.5, true, true, (3, 1.0), false, 0.0),
        ("zigzag 2", &ZIGZAG, 0.0, 2.0, 28.5, true, false, (3, 2.5), false, 0.0),
        ("L", &ELL, 17.0, 2.0, 32.0, false, false, (0, 0.0), true, 0.3),
        ("V", &VEE, 45.0, 3.0, 32.0, true, false, (0, 0.0), false, 0.3),
        ("star", &star, 0.0, 3.0, 28.5, false, true, (2, 1.0), true, 0.3),
        ("zigzag 3", &ZIGZAG, 17.0, 3.0, 32.0, true, false, (0, 0.0), false, 0.3),
        ("zigzag tabs", &ZIGZAG, 17.0, 2.0, 30.5, false, false, (2, 2.5), false, 0.0),
    ];
    for (what, pts, deg, stepdown, bottom_z, blend, equal_steps, (tab_count, tab_height), climb, stock_to_leave) in rows {
        let mut p = arc_params(blend, Lead::Arc { radius: 1.5 }, bottom_z);
        p.links.level = Link::Auto;
        let a = &mut p.links.approach;
        (a.stay_down_closed, a.tool_flute, a.center_cutting, a.equal_steps) = (true, 40.0, true, equal_steps);
        let p = ContourParams { stepdown, climb, stock_to_leave, tab_count, tab_width: 4.0, tab_height, ..p };
        assert_one_stepdown(what, &turned(pts, deg), &p, 1.0);
    }
}

#[test]
fn the_ramp_chord_across_the_core_reads_the_top_of_the_stock() {
    for level in [Link::Clearance, Link::Retract] {
        for depth in [0.5, 1.0] {
            let base = params(Entry3D::Ramp, false, Links { level, ..Links::PLANAR });
            let mut p = ContourParams { side: Side::Inside, lead: Lead::Arc { radius: 11.0 }, stepdown: 0.5, bottom_z: base.top_z - depth, ..base };
            p.links.approach.plunge_height = 0.5;
            p.links.approach.center_cutting = true;
            assert_one_stepdown(&format!("{level:?}, {depth} mm deep"), &turned(&SQUARE, 0.0), &p, 0.5);
        }
    }
}

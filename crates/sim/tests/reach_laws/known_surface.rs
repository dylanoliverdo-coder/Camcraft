//! #9658: a rapid is free only where the surface is known. Where it is not (a part mesh that is open, a part
//! coarser than promised, the cut of a form mill, a roof over a cut), a rapid that was held before stays held.
//! Each job here has metal in the way of its last move, with the depth worked out by hand or by a judge of its own.
//!
//! Provenance: our own fixtures; the depths are plane geometry.
//!
//! Gate map (#9658): covers camcraft_sim::verify (rapids, rapids_capsule, rapids_posed, peak, rest).

use super::sideways_rapids::{at, rect};
use camcraft_sim::cl::{Move, MoveKind, Toolpath};
use camcraft_sim::geo2d::{Loop, Point2, Region};
use camcraft_sim::geometry::{Point3, Triangle, cube, cylinder};
use camcraft_sim::verify::{Cutter, Mode, RoundBar, ToolGeom, VerifyContext, Warning, verify};
use camcraft_tools::form_mill::{FormPreset, FormSpec};
use camcraft_tools::tools::{Tool, ToolKind};
use camcraft_tools::undercut::cutter;

type P3 = (f64, f64, f64);

fn tool(radius: f64) -> ToolGeom {
    ToolGeom { radius, nose_radius: 0.0, flute_len: 20.0, shank_radius: radius, shank_len: 20.0, holder_radius: radius, holder_len: 1.0 }
}

fn bounds(x: (f64, f64), y: (f64, f64)) -> Region {
    let ring = [(x.0, y.0), (x.1, y.0), (x.1, y.1), (x.0, y.1)].map(|(x, y)| Point2::new(x, y));
    Region::new(vec![Loop::new(ring.to_vec()).expect("a loop")]).expect("a region")
}

fn rapid(a: P3, b: P3) -> Move {
    at(MoveKind::Rapid, a, b)
}

fn feed(a: P3, b: P3) -> Move {
    at(MoveKind::Feed, a, b)
}

/// Whether the last move is named as a rapid in stock.
fn held(moves: &[Move], cx: &VerifyContext) -> bool {
    verify(&Toolpath { moves: moves.to_vec(), ..Toolpath::default() }, cx).contains(&Warning::RapidInStock { at: moves.len() - 1 })
}

/// A block whose section in X and Z has a groove open to -X, with no lid: one shell, each other edge shared.
fn grooved_block_with_no_lid() -> Vec<Triangle> {
    let (y0, y1) = (20.0, 80.0);
    let p = |(x, z): (f64, f64), y: f64| Point3::new(x, y, z);
    let mut all = Vec::new();
    for (x0, x1, z0, z1) in [(20.0, 60.0, 0.0, 4.5), (60.0, 80.0, 0.0, 4.5), (60.0, 80.0, 4.5, 6.0), (20.0, 60.0, 6.0, 9.5), (60.0, 80.0, 6.0, 9.5)] {
        let c = [(x0, z0), (x1, z0), (x1, z1), (x0, z1)];
        all.extend([Triangle::new(p(c[0], y0), p(c[1], y0), p(c[2], y0)), Triangle::new(p(c[0], y0), p(c[2], y0), p(c[3], y0))]);
        all.extend([Triangle::new(p(c[0], y1), p(c[2], y1), p(c[1], y1)), Triangle::new(p(c[0], y1), p(c[3], y1), p(c[2], y1))]);
    }
    let ring = [(20.0, 0.0), (60.0, 0.0), (80.0, 0.0), (80.0, 4.5), (80.0, 6.0), (80.0, 9.5), (60.0, 9.5), (20.0, 9.5), (20.0, 6.0), (60.0, 6.0), (60.0, 4.5), (20.0, 4.5)];
    for k in 0..ring.len() {
        let (a, b) = (ring[k], ring[(k + 1) % ring.len()]);
        if a.1 < 9.4 || b.1 < 9.4 {
            all.extend([Triangle::new(p(a, y0), p(a, y1), p(b, y1)), Triangle::new(p(a, y0), p(b, y1), p(b, y0))]);
        }
    }
    all
}

/// Case 1: between the top facet over a point and the first plane of the path over it, the walls of an open mesh
/// have metal that no facet and no section shows. The rapid is 2.0 and 2.5 mm under the end of those walls.
#[test]
fn a_rapid_in_the_walls_of_an_open_part_is_held() {
    let stock = bounds((0.0, 100.0), (0.0, 100.0));
    let job = |model: &[Triangle], radius: f64, corner_r: f64, moves: &[Move]| {
        let tool = tool(radius);
        let cutter = Some(Cutter { corner_r, ..Cutter::flat(&tool) });
        let cx = VerifyContext { region: &stock, stock: Some(&stock), model: Some(model), tool: &tool, cutter, mode: Mode::Area, stock_top_z: 10.0, clearance_z: 20.0, gouge_tol: 0.01, z_tol: 1e-6, ..Default::default() };
        held(moves, &cx)
    };
    let mut passes = Vec::new();
    let block = cube(Point3::new(20.0, 20.0, 5.0), Point3::new(80.0, 80.0, 9.5)).facets;
    let mut two = cube(Point3::new(20.0, 20.0, 0.0), Point3::new(80.0, 80.0, 5.0)).facets.to_vec();
    two.extend(block.iter().filter(|t| t.a.z.min(t.b.z).min(t.c.z) < 9.4));
    assert_eq!(two.len(), 22);
    let cuts = [feed((35.0, 50.0, 10.0), (35.0, 50.0, 4.995)), feed((35.0, 50.0, 4.995), (65.0, 50.0, 4.995))];
    for (name, last) in [("two bodies, across", rapid((45.0, 50.0, 7.0), (55.0, 50.0, 7.0))), ("two bodies, 1 mm across", rapid((49.5, 50.0, 7.0), (50.5, 50.0, 7.0))), ("two bodies, down", rapid((50.0, 50.0, 12.0), (50.0, 50.0, 7.0)))] {
        if !job(&two, 2.0, 0.0, &[&cuts[..], &[last]].concat()) {
            passes.push(name);
        }
    }
    let groove = grooved_block_with_no_lid();
    let mut cuts = vec![feed((35.0, 44.0, 10.0), (35.0, 44.0, 4.0))];
    cuts.extend((0..=120).map(|k| 44.0 + 0.1 * f64::from(k)).map(|y| feed((35.0, y, 4.0), (65.0, y, 4.0))));
    for (name, last) in [("groove, across", rapid((45.0, 50.0, 7.5), (55.0, 50.0, 7.5))), ("groove, down", rapid((50.0, 50.0, 12.0), (50.0, 50.0, 7.5)))] {
        if !job(&groove, 3.0, 3.0, &[&cuts[..], &[last]].concat()) {
            passes.push(name);
        }
    }
    assert!(passes.is_empty(), "rapids in the walls that pass: {passes:?}");
}

/// Case 2: a boss of the part stands 5 mm out of a lying bar. The mesh of the part can be 0.5 mm under the true
/// part, and the rapid is 0.2 mm over the mesh. So it can be 0.3 mm deep. A part of unknown error is held too.
#[test]
fn a_rapid_over_a_coarse_part_in_a_lying_bar_is_held() {
    let turn = |p: Point3| Point3::new(p.z - 30.0, p.y, -p.x);
    let bar: Vec<Triangle> = cylinder(50.0, 60.0, 64).facets.iter().map(|t| Triangle::new(turn(t.a), turn(t.b), turn(t.c))).collect();
    let boss = cube(Point3::new(-10.0, 17.0, 10.0), Point3::new(10.0, 23.0, 20.0)).facets.to_vec();
    let stock = bounds((-30.0, 30.0), (-25.0, 25.0));
    let tool = tool(1.0);
    let mut passes = Vec::new();
    for (name, model_excess) in [("0.5 mm coarse", 0.5), ("of unknown error", f64::NAN)] {
        let cx = VerifyContext {
            region: &stock,
            stock: Some(&stock),
            model: Some(&boss),
            tool: &tool,
            cutter: Some(Cutter::flat(&tool)),
            mode: Mode::Envelope,
            stock_top_z: 25.0,
            clearance_z: 40.0,
            gouge_tol: 0.01,
            z_tol: 1e-6,
            analytic_stock: true,
            round_bar: RoundBar::of(&bar),
            stock_facets: Some(&bar),
            model_excess,
            ..Default::default()
        };
        assert!(cx.round_bar.is_some());
        for (way, last) in [("across", rapid((-5.0, 20.0, 20.2), (5.0, 20.0, 20.2))), ("down", rapid((0.0, 20.0, 40.0), (0.0, 20.0, 20.2)))] {
            if !held(&[last], &cx) {
                passes.push((name, way));
            }
        }
    }
    assert!(passes.is_empty(), "rapids that pass: {passes:?}");
}

/// Case 3: a leaning ball cuts a slot in the stock over a roof, and goes back beside it, 0.3 mm in the metal. A cut
/// under the roof cleared nothing over it, so its tip plane is no answer for the stock there.
#[test]
fn a_leaning_rapid_in_the_stock_over_a_roof_is_held() {
    let side = |x: (f64, f64), z: (f64, f64)| cube(Point3::new(x.0, -20.0, z.0), Point3::new(x.1, 20.0, z.1)).facets.to_vec();
    let part = [side((-20.0, 20.0), (0.0, 2.0)), side((-20.0, 20.0), (6.0, 8.0))].concat();
    let stock = rect(20.0);
    let (tool, tilt) = (tool(1.0), std::f64::consts::FRAC_1_SQRT_2);
    let cx = VerifyContext { region: &stock, stock: Some(&stock), model: Some(&part), tool: &tool, cutter: Some(Cutter { corner_r: 1.0, ..Cutter::flat(&tool) }), mode: Mode::Envelope, stock_top_z: 10.0, clearance_z: 20.0, gouge_tol: 0.01, z_tol: 1e-6, ..Default::default() };
    let lean = |m: Move| Move { axis: Some([tilt, 0.0, tilt]), ..m };
    let up = |m: Move| Move { axis: Some([0.0, 0.0, 1.0]), ..m };
    let under = up(feed((1.2, -15.0, 3.0), (1.2, 15.0, 3.0)));
    let beside = up(feed((-30.0, -15.0, 7.0), (-30.0, 15.0, 7.0)));
    // The tool turns in the air, so that the whole slot is cut in one pose.
    let turn = lean(rapid((-30.0, 15.0, 60.0), (0.0, -10.0, 60.0)));
    let slot = lean(feed((0.0, -10.0, 8.6), (0.0, 10.0, 8.6)));
    let mut passes = Vec::new();
    for aside in [0.2, 0.3, 0.4] {
        let back = lean(rapid((aside, 5.0, 8.6), (aside, -5.0, 8.6)));
        for (name, cuts) in [("no cut under the roof", vec![beside, turn, slot]), ("a cut under the roof", vec![under, beside, turn, slot])] {
            if !held(&[&cuts[..], &[back]].concat(), &cx) {
                passes.push((name, aside));
            }
        }
    }
    assert!(passes.is_empty(), "rapids that pass: {passes:?}");
}

/// A form mill with the drawn `points` and the diameter and flute length of its data sheet.
fn form(points: &[[f64; 3]], diameter: f64, flute_len: f64) -> Tool {
    let mut t = cutter(ToolKind::FormMill, 1.0, 1.0, 12.7, 30.0, 0.0);
    t.form = Some(FormSpec { preset: None, pilot_len: 0.0, points: points.to_vec() });
    // The shank and the holder are thinner than the head: nothing over the outline reaches its radius.
    (t.diameter, t.flute_len, t.shank_d, t.holder_d) = (diameter, flute_len, 0.75 * diameter, 0.75 * diameter);
    t
}

/// How low a dive at (0, 0) can go beside one cut that falls along X, with `lift` the true profile of the radius `r`.
/// Each millimetre under that is a millimetre of metal. The top of the stock is at Z10.
fn touch(r: f64, lift: &dyn Fn(f64) -> f64, tip: impl Fn(f64) -> f64) -> f64 {
    const N: i32 = 60;
    let mut high = f64::NEG_INFINITY;
    for (ix, iy) in (-N..=N).flat_map(|ix| (-N..=N).map(move |iy| (ix, iy))) {
        let (x, y) = (r * f64::from(ix) / f64::from(N), r * f64::from(iy) / f64::from(N));
        if x.hypot(y) > r - 0.02 {
            continue;
        }
        let half = (r * r - y * y).sqrt();
        let left = (0..=400).map(|k| x - half + 2.0 * half * f64::from(k) / 400.0).map(|c| tip(c) + lift((c - x).hypot(y).min(r))).fold(10.0, f64::min);
        high = high.max(left - lift(x.hypot(y)));
    }
    high
}

/// Case 4 and 5: a cone whose outline ends 3e-7 mm under the radius of its tool, which the tool table permits, one
/// that ends at the radius, and a concave arc that starts straight up. Each dive into the slope of its cut is held.
#[test]
fn a_dive_into_the_slope_of_a_form_mill_is_held() {
    let short = form(&[[0.0, 0.0, 0.0], [0.0, 0.1, 0.0], [0.95, 1.999_999_7, 0.0]], 4.0, 0.95);
    let even = form(&[[0.0, 0.0, 0.0], [0.0, 0.1, 0.0], [0.95, 2.0, 0.0]], 4.0, 0.95);
    let arc = form(&[[0.0, 0.0, 0.0], [0.0, 0.5, -1.5], [1.5, 2.0, 0.0]], 4.0, 1.5);
    let point = |rho: f64| (rho - 0.1).max(0.0) * 0.5;
    let hollow = |rho: f64| if rho <= 0.5 { 0.0 } else { (2.25 - (2.0 - rho).powi(2)).max(0.0).sqrt() };
    let stock = rect(15.0);
    let mut passes = Vec::new();
    for (name, tool, lift) in [("short", &short, &point as &dyn Fn(f64) -> f64), ("even", &even, &point), ("arc", &arc, &hollow)] {
        let (geom, cutter) = (tool.geom(), Cutter::of(tool));
        assert!(cutter.outline.is_some(), "{name}: the outline is read: {:?}", tool.meridian().err());
        let cx = VerifyContext { region: &stock, stock: Some(&stock), tool: &geom, cutter: Some(cutter), mode: Mode::Area, stock_top_z: 10.0, clearance_z: 20.0, gouge_tol: 0.01, z_tol: 1e-3, ..Default::default() };
        for slope in [0.3, 0.55, 1.0] {
            let cut = feed((-8.0, 0.0, 6.0 + 8.0 * slope), (8.0, 0.0, 6.0 - 8.0 * slope));
            let low = touch(geom.radius, lift, |x| if x.abs() <= 8.0 { 6.0 - slope * x } else { 10.0 });
            for deep in [0.7, 0.4, 0.1, 0.05] {
                if !held(&[cut, rapid((0.0, 0.0, 20.0), (0.0, 0.0, low - deep))], &cx) {
                    passes.push(format!("{name}, slope {slope}: {deep} mm of metal"));
                }
            }
        }
    }
    assert!(passes.is_empty(), "{passes:#?}");
}

/// A dive beside a slope that a concave arc cut, 0.024 to 0.075 mm deep, and one into the metal that only the bearing
/// of a form mill went through. The flutes of that one start 5 mm over its tip and 6.35 mm from its axis, so the lowest
/// of them over the axis is at Z14.94: the dives are 2.94 and 0.94 mm deep.
#[test]
fn a_dive_beside_an_arc_and_one_under_a_bearing_are_held() {
    let stock = rect(50.0);
    let roundover = |radius: f64, pilot_radius: f64, pilot: f64, shank: f64| {
        let mut t = cutter(ToolKind::FormMill, 1.0, 1.0, shank, 30.0, 0.0);
        t.form = Some(FormSpec::from_preset(FormPreset::Roundover { radius, pilot_radius, height: radius + 3.15 }, pilot).expect("a form"));
        t.settle_form();
        (t.shank_d, t.holder_d) = (shank, shank);
        t
    };
    let mut passes = Vec::new();
    let mut job = |tool: &Tool, top: f64, cut: Move, (y, z): (f64, f64)| {
        let geom = tool.geom();
        let cx = VerifyContext { region: &stock, stock: Some(&stock), tool: &geom, cutter: Some(Cutter::of(tool)), mode: Mode::Area, stock_top_z: top, clearance_z: 40.0, gouge_tol: 0.01, z_tol: 1e-3, ..Default::default() };
        if !held(&[cut, rapid((0.0, y, 30.0), (0.0, y, z))], &cx) {
            passes.push(format!("R{}, top {top}, dive to Z{z}", geom.radius));
        }
    };
    let slope = feed((-30.0, 0.0, 12.3), (30.0, 0.0, 11.7));
    for (radius, pilot_radius, dive) in [(6.35, 6.35, (0.000_97, 12.060_99)), (10.0, 6.35, (0.000_98, 12.075)), (12.7, 6.35, (0.000_99, 12.083_57)), (1.5, 0.5, (0.000_96, 12.029_66))] {
        let tool = roundover(radius, pilot_radius, 0.0, 2.0 * pilot_radius.min(5.0));
        for top in [14.0, 20.0, 30.0] {
            job(&tool, top, slope, dive);
        }
    }
    let bearing = roundover(6.35, 6.35, 5.0, 10.0);
    for top in [20.0, 21.0, 30.0] {
        for z in [12.0, 14.0] {
            job(&bearing, top, feed((-30.0, 0.0, 16.0), (30.0, 0.0, 6.0)), (0.0, z));
        }
    }
    assert!(passes.is_empty(), "dives that pass: {passes:#?}");
}

/// A tip that is taller than its flutes never cuts at its full radius. In a groove with its floor at Z5 and walls at
/// Z9 from Y3.1 to Y5 the pass leaves the wall from Y4.5 on (the cone), and the rapid at Z8.2 is 0.8 mm under its top.
#[test]
fn a_rapid_beside_the_cut_of_a_tip_with_short_flutes_is_held() {
    let block = |x: (f64, f64), y: (f64, f64), top: f64| cube(Point3::new(x.0, y.0, 0.0), Point3::new(x.1, y.1, top)).facets.to_vec();
    let along = (-25.0, 25.0);
    let groove = [block(along, (-20.0, -5.0), 6.0), block(along, (-5.0, -3.1), 9.0), block(along, (-3.1, 3.1), 5.0), block(along, (3.1, 5.0), 9.0), block(along, (5.0, 20.0), 6.0), block((25.0, 30.0), (-20.0, 20.0), 10.0)].concat();
    let stock = bounds((-25.0, 30.0), (-20.0, 20.0));
    for (name, flute_len, corner_r, tip_angle) in [("cone", 3.0, 0.0, 90.0), ("ball", 3.0, 5.0, 0.0), ("bull nose", 2.0, 4.0, 0.0)] {
        let tool = ToolGeom { flute_len, shank_radius: 2.0, ..tool(5.0) };
        let cutter = Some(Cutter { corner_r, tip_angle, ..Cutter::flat(&tool) });
        let cx = VerifyContext { region: &stock, stock: Some(&stock), tool: &tool, cutter, mode: Mode::Area, stock_top_z: 10.0, clearance_z: 30.0, gouge_tol: 0.01, z_tol: 1e-3, stock_facets: Some(&groove), ..Default::default() };
        let pass = feed((-20.0, 0.5, 4.992), (20.0, 0.5, 4.992));
        assert!(held(&[pass, rapid((20.0, 0.5, 8.2), (20.0, 16.5, 8.2))], &cx), "{name}");
    }
}

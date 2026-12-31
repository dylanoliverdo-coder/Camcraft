//! #8946: the lifted links beside workholding, in a second setup that takes the stock of the first, and over what a pattern folder cut.
//!
//! Provenance: our own rectangles, clamp blocks and stock. No vendor material.

use super::*;
use camcraft_app::commands::{AlignPartToSetup, CreateSetup, ImportModel, TagFixture};
use camcraft_app::geometry::{cube, quat_from_yaw};
use camcraft_app::schema::Location;
use camcraft_app::setup_stock::{self, StockSource};

/// A sketch on `layer` for each outline.
fn sketch(w: &World, h: &mut History, file: &str, outlines: &[(&str, [(f64, f64); 4])]) {
    let lines: String = outlines
        .iter()
        .map(|(layer, o)| {
            format!("0\nLWPOLYLINE\n8\n{layer}\n90\n4\n70\n1\n{}", o.map(|(x, y)| format!("10\n{x}\n20\n{y}\n")).concat())
        })
        .collect();
    let dxf = format!(
        "0\nSECTION\n2\nHEADER\n9\n$INSUNITS\n70\n4\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n{lines}0\nENDSEC\n0\nEOF\n"
    );
    h.execute(w, ImportDxf::from_bytes(w, None, file, dxf.as_bytes(), &DxfOptions::default()).expect("dxf"));
}

fn blank() -> (World, History) {
    let (w, mut h) = (camcraft_app::world::new_world(), History::default());
    let shape = StockShape::Box { dx: 40.0, dy: 40.0, dz: STOCK };
    h.execute(&w, SetStock::new(&w, shape, Default::default()).expect("stock"));
    let tool = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("catalog");
    h.execute(&w, AddTool::new(&w, TOOL, tool).expect("tool"));
    (w, h)
}

/// The small rectangle in the first setup, or in a second one that takes the stock of the first and holds it turned 90 degrees.
fn held(second: bool) -> (World, History) {
    if !second {
        return world(17.29, 9.16, STOCK);
    }
    let (w, mut h) = blank();
    h.execute(&w, CreateSetup::new(&w, None, None).expect("Setup1"));
    h.execute(&w, CreateSetup::new(&w, None, Some("Setup1")).expect("Setup2"));
    let turn = Location { rot: quat_from_yaw(std::f64::consts::FRAC_PI_2), ..Default::default() };
    h.execute(&w, AlignPartToSetup::new(&w, "Setup2", Some(turn)).expect("turn"));
    assert_eq!(setup_stock::effective(&w, "Setup2"), Some(StockSource::FromPrevious));
    sketch(&w, &mut h, "r.dxf", &[("r", rectangle(17.29, 9.16, std::f64::consts::FRAC_PI_2))]);
    (w, h)
}

/// The loops beside a fixture block in the XY range `x`, `y` and the Z range `z`, lifted or (in a pattern folder) as the plan, with
/// the posted text.
fn clamped(second: bool, clearance: f64, [x, y, z]: [[f64; 2]; 3], in_folder: bool) -> (Made, String) {
    let (w, mut h) = held(second);
    let mesh = cube(Point3::new(x[0], y[0], z[0]), Point3::new(x[1], y[1], z[1]));
    h.execute(&w, ImportModel::from_mesh("clamp", mesh));
    h.execute(&w, TagFixture::new(&w, "clamp", second.then_some("Setup2")).expect("fixture"));
    let mut p = loops();
    let OpParams::Adaptive2D { clearance_z, .. } = &mut p else { unreachable!("an Adaptive") };
    *clearance_z = Height::fixed(clearance);
    create(&w, &mut h, p);
    if in_folder {
        folder(&w, &mut h, 2);
    }
    let m = generate(&w, &mut h);
    let text = posting::post_setup_unwritten(&w).map(|p| p.program).unwrap_or_default();
    (m, text)
}

/// The XY ends of the posted rapids.
fn rapid_ends(text: &str) -> Vec<(f64, f64)> {
    let word = |l: &str, a: &str| l.split(a).nth(1)?.split(' ').next()?.parse::<f64>().ok();
    text.lines().filter(|l| l.starts_with("G00 X")).filter_map(|l| Some((word(l, " X")?, word(l, " Y")?))).collect()
}

/// A clamp on the stock, 0.5 mm clear of the 8 mm shank beside the long crossings, with its top over the stock and under the
/// clearance plane.
#[test]
fn a_clamp_beside_the_crossing_does_not_stop_the_lift() {
    const EDGE: f64 = 6.08;
    let top = [10.0, CLEARANCE - 2.0];
    for (second, block) in [(false, [[-5.0, 5.0], [EDGE, 9.0], top]), (true, [[-9.0, -EDGE], [-5.0, 5.0], top])] {
        let what = format!("second setup {second}");
        let ((m, text), (plan, _)) = (clamped(second, CLEARANCE, block, false), clamped(second, CLEARANCE, block, true));
        assert_lifted(&m, &plan, &what);
        let ends = rapid_ends(&text);
        // Each rapid runs beside the clamp's near edge, so the ends bound its distance from it.
        let near = ends.iter().map(|&(x, y)| if second { x + EDGE } else { EDGE - y }).fold(f64::INFINITY, f64::min);
        assert!(!ends.is_empty() && near >= 4.5 - 1e-3, "{what}: a posted rapid is {near} mm from the clamp");
    }
}

/// The links keep their XY when they are lifted, so only steel that hangs over the holder of the plan is struck by the lift alone. The
/// holder ends at Z 98 on a link at Z 8, and reaches Z 110 on the clearance plane. The block is out of its reach at both ends of the
/// program, which stand on that plane in the plan too. Its top is over that plane, so the refusal names the first rapid as well.
#[test]
fn a_clamp_that_the_lifted_crossing_strikes_keeps_the_plan_and_its_refusal() {
    let z = [100.0, 104.0];
    for (second, block) in [(false, [[-2.0, 2.0], [21.0, 25.0], z]), (true, [[23.0, 27.0], [-2.0, 2.0], z])] {
        let what = format!("second setup {second}");
        let ((m, _), (plan, _)) = (clamped(second, CLEARANCE, block, false), clamped(second, CLEARANCE, block, true));
        assert_plan(&m, &plan, &what);
        let why = m.post.expect_err("held");
        assert!(why.contains("travels through stock") && !why.contains("strikes a fixture"), "{what}: the plan clears the clamp: {why}");
    }
}

/// The same blocks under a clearance plane at Z 120, so no height law reads them. Each crossing passes over them; only the way up
/// from a link end takes the holder through them. The check of the workholding alone keeps the plan here.
#[test]
fn a_clamp_that_only_the_way_up_strikes_keeps_the_plan() {
    const HIGH: f64 = 120.0;
    let z = [100.0, 104.0];
    for (second, block) in [(false, [[-2.0, 2.0], [21.0, 25.0], z]), (true, [[23.0, 27.0], [-2.0, 2.0], z])] {
        let what = format!("second setup {second}");
        // Control: 10 mm further off, out of the holder's reach, the same program is lifted and posts.
        let off = if second { [[33.0, 37.0], block[1], z] } else { [block[0], [31.0, 35.0], z] };
        let (clear, _) = clamped(second, HIGH, off, false);
        assert!(clear.lifted && clear.post.is_ok(), "{what}: {:?}", clear.post);
        let ((m, _), (plan, _)) = (clamped(second, HIGH, block, false), clamped(second, HIGH, block, true));
        assert_plan(&m, &plan, &what);
        let why = m.post.expect_err("held");
        assert!(why.contains("travels through stock") && !why.contains("fixture"), "{what}: the plan clears the clamp: {why}");
    }
}

/// Where the lifted path of [`closed_way_down`] comes down on 0.28 mm2 of stock.
const PATCH: (f64, f64) = (-7.11, -8.571);

/// The pocket whose way down only the whole disc shows closed, after a small pocket `E` that a pattern folder cuts at `x` and at
/// 23 mm toward -X of it. `off` is the number of a copy that is switched off.
fn closed_way_down(x: f64, off: Option<u32>, in_folder: bool) -> (Made, String) {
    let (w, mut h) = blank();
    let island = rectangle(7.0, 7.0, 0.0).map(|(x, y)| (x - 0.8, y - 2.4));
    let small = rectangle(8.0, 8.0, 0.0).map(|(dx, dy)| (dx + x, dy + PATCH.1));
    sketch(&w, &mut h, "r.dxf", &[("r", rectangle(23.7, 24.9, 0.0)), ("r", island), ("e", small)]);
    let mut e = op(OpType::Pocket, Link::Retract, Entry3D::Plunge, false);
    let OpParams::Pocket { retract_z, top_z, bottom_z, .. } = &mut e else { unreachable!("a Pocket") };
    (*retract_z, *top_z, *bottom_z) = (Some(Height::fixed(15.0)), Height::fixed(STOCK), Height::fixed(6.0));
    let layer = SrcRef::Selection(vec![GeoSel { entity: "r".into(), feature: FeatureSel::SketchLayer("e".into()) }]);
    h.execute(&w, CreateOperation::new(&w, "E", TOOL, layer, e).expect("E"));
    let kind = PatternKind::Linear { dir: [-1.0, 0.0, 0.0], count: 2, spacing: 23.0 };
    h.execute(&w, CreatePatternFolder::new(&w, &kind, PatternOrder::ByTool, &["E".to_owned()]).expect("folder"));
    if let Some(copy) = off {
        let (name, _) = pattern_folder::folders(&w).pop().expect("a folder");
        h.execute(&w, SetPatternInstanceEnabled::new(&w, &name, copy, false).expect("off"));
    }
    h.execute(&w, GenerateOperation::new(&w, "E").expect("generate E"));
    let mut p = op(OpType::Pocket, Link::KeepDown, Entry3D::Plunge, false);
    let OpParams::Pocket { stepover, bottom_z, links, .. } = &mut p else { unreachable!("a Pocket") };
    (*stepover, *bottom_z, links.pass) = (1.3, Height::fixed(4.0), Link::Retract);
    create(&w, &mut h, p);
    if in_folder {
        folder(&w, &mut h, 2);
        // A second folder can make `E` stale.
        h.execute(&w, GenerateOperation::new(&w, "E").expect("generate E again"));
    }
    let m = generate(&w, &mut h);
    let text = posting::post_setup_unwritten(&w).map(|p| p.program).unwrap_or_default();
    (m, text)
}

#[test]
fn a_way_down_that_a_folder_cut_ahead_has_cleared_is_lifted() {
    for off in [None, Some(2)] {
        let ((m, text), (plan, _)) = (closed_way_down(PATCH.0, off, false), closed_way_down(PATCH.0, off, true));
        assert_lifted(&m, &plan, &format!("off {off:?}"));
        assert!(text.contains("G00 X-7.11 Y-8.571 Z20.\nG00 X-7.11 Y-8.571 Z8.\n"), "the way down over the patch");
    }
}

/// The copy of `E` takes the patch, or stops short of it: its cut is not proved there, so the plan stays.
#[test]
fn a_way_down_that_only_a_pattern_copy_could_clear_keeps_the_plan() {
    for x in [PATCH.0 + 23.0, PATCH.0 + 31.0] {
        let ((m, _), (plan, _)) = (closed_way_down(x, None, false), closed_way_down(x, None, true));
        assert_plan(&m, &plan, &format!("E at {x}"));
        assert!(m.post.is_err_and(|e| e.contains("travels through stock")));
    }
}

/// With copy 1 off, `E` is not cut at its own place, so the patch stands there. Needs #9101.
#[test]
fn a_way_down_over_a_folder_whose_own_place_is_off_keeps_the_plan() {
    let ((m, _), (plan, _)) = (closed_way_down(PATCH.0, Some(1), false), closed_way_down(PATCH.0, Some(1), true));
    assert_plan(&m, &plan, "copy 1 off");
    assert!(m.post.is_err_and(|e| e.contains("travels through stock")));
}

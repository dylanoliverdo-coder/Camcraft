//! #10010: the readers of the stock that are no workholding. Behind an own stock in the same hold a new hole
//! pattern, a stock corner and the floor of a V-Carve read the metal that stands. What is saved does not move.
//! Provenance: our own fixtures.

use super::steel::{Job, chain, face_in, slab};
use super::*;
use camcraft_app::commands::{DxfOptions, ImportDxf, SetWcsOrigin};
use camcraft_app::geo2d::Point2;
use camcraft_app::hole_pattern_op::{self, HoleKind, HolePatternSpec, SpotSpec};

/// Setup1 faces the block to `z`, Setup2 is an empty copy, and Setup3 takes the part over in the same hold. The
/// setups `turned` hold the part turned over, about the middle of its 20 mm.
fn faced(turned: &[&str], z: f64) -> Job {
    let mut j = chain(3, slab([30.0, 24.0], 0.0, 20.0), RAW);
    for s in turned {
        j.1.execute(&j.0, AlignPartToSetup::preset(&j.0, s, AlignPreset::FlipX).expect("turn"));
    }
    face_in(&mut j, "Setup1", "Top", z);
    assert!(pick(&j.0, &mut j.1, "Setup3", StockSource::FromPrevious));
    activate(&j.0, &mut j.1, "Setup3");
    j
}

/// Entry and floor of the holes, and the bottom of the spot.
fn heights(world: &World) -> [f64; 3] {
    let params = |name: &str| model::operation_of(world, &model::find_by_name(world, name).expect(name)).expect(name).params;
    let (OpParams::Drill { holes, .. }, OpParams::Drill { bottom_z: Some(spot), .. }) = (params("Holes"), params("Spot")) else { panic!("two drills") };
    [holes[0].entry_z, holes[0].floor_z, spot.offset]
}

fn pattern(j: &mut Job, top: f64) {
    let spec = HolePatternSpec {
        kind: HoleKind::Drill,
        tool: "DR-0400".into(),
        name: "Holes".into(),
        points: vec![Point2::new(0.0, 0.0)],
        diameter: 4.0,
        depth: 5.0,
        top,
        through: false,
        patch: Default::default(),
        spot: Some(SpotSpec { tool: "DR-0400".into(), name: "Spot".into(), depth: 1.0 }),
    };
    hole_pattern_op::add(&j.0, &mut j.1, spec, &hole_pattern_op::apply_fields).expect("a pattern");
}

#[test]
fn a_new_hole_pattern_starts_on_the_metal() {
    let mut j = faced(&[], 27.0);
    let top = hole_pattern_op::default_top(&j.0).expect("a top");
    pattern(&mut j, top);
    assert_eq!(heights(&j.0), [27.0, 22.0, 26.0]);
}

/// A project of before has the heights of the uncut block. They stay, and so does each path.
#[test]
fn a_saved_hole_pattern_does_not_move() {
    let mut j = faced(&[], 27.0);
    pattern(&mut j, 29.0);
    for name in ["Spot", "Holes"] {
        j.1.execute(&j.0, GenerateOperation::new(&j.0, name).expect(name));
    }
    let program = |w: &World| posting::post_setup_unwritten(w).map(|p| p.program).map_err(|e| e.to_string());
    let opened = new_world();
    project::open(&opened, &project::save_text(&j.0).expect("save")).expect("open");
    assert_eq!(heights(&opened), [29.0, 24.0, 28.0]);
    assert!(program(&j.0).is_ok(), "{:?}", program(&j.0));
    assert_eq!(program(&opened), program(&j.0));
}

#[test]
fn a_stock_corner_is_on_the_metal() {
    let mut j = faced(&["Setup3"], 27.0);
    let zero = |j: &Job| posting::wcs_context(&j.0, Some("Setup3")).1[2];
    let cmd = SetWcsOrigin::on_stock_point(&j.0, Some("Setup3"), [0, 0, 0], Location::default().rot).expect("the corner");
    j.1.execute(&j.0, cmd);
    assert!(near(zero(&j), -7.0), "{}", zero(&j));
    // One that is saved at the old corner stays there.
    let old = Location { pos: Point3::new(-32.0, -26.86, -9.0), ..Default::default() };
    j.1.execute(&j.0, SetWcsOrigin::for_setup(&j.0, Some("Setup3"), old).expect("the old corner"));
    let opened = new_world();
    project::open(&opened, &project::save_text(&j.0).expect("save")).expect("open");
    assert!(near(posting::wcs_context(&opened, Some("Setup3")).1[2], -9.0));
}

/// The floor of a carve is judged against the metal: Setup1 and Setup2 hold the part turned over, and Setup1 takes
/// 2 mm off the side that is down in Setup3. Z 1 is in the block of Setup2 and 1 mm under the part.
fn carve(bottom: f64) -> String {
    const DXF: &str = "0\nSECTION\n2\nHEADER\n9\n$INSUNITS\n70\n4\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n0\nCIRCLE\n8\nO\n10\n0\n20\n0\n40\n3\n0\nENDSEC\n0\nEOF\n";
    let mut j = faced(&["Setup1", "Setup2"], 18.0);
    let tool = catalog().into_iter().find(|(n, _)| *n == "CM-0600-90").map(|(_, t)| t).expect("tool");
    j.1.execute(&j.0, AddTool::new(&j.0, "V", tool).expect("tool"));
    j.1.execute(&j.0, ImportDxf::from_bytes(&j.0, Some("Setup3"), "mark.dxf", DXF.as_bytes(), &DxfOptions::default()).expect("a drawing"));
    let mut p = seed_params(OpType::VCarve.ordinal());
    let OpParams::VCarve { clearance_z, top_z, bottom_z, .. } = &mut p else { panic!("a carve") };
    (*clearance_z, *top_z, *bottom_z) = (Height::fixed(80.0), Height::fixed(29.0), Height::fixed(bottom));
    j.1.execute(&j.0, CreateOperation::new(&j.0, "Carve", "V", SrcRef::Entity("mark".into()), p).expect("a carve"));
    GenerateOperation::new(&j.0, "Carve").err().map(|e| e.to_string()).unwrap_or_default()
}

#[test]
fn a_v_carve_under_the_metal_is_refused() {
    assert!(carve(1.0).contains("is under the stock bottom Z2.000"), "{}", carve(1.0));
    assert_eq!(carve(2.5), "");
}

/// The top of a new pattern in the hold of the cut.
pub(super) fn top_of_a_new_pattern() -> String {
    hole_pattern_op::default_top(&faced(&[], 27.0).0).map_or_else(|e| format!("{e:?}"), |z| format!("Z {z:.3}"))
}

/// The lowest stock corner of Setup3, turned over.
pub(super) fn a_new_stock_corner() -> String {
    let mut j = faced(&["Setup3"], 27.0);
    let cmd = SetWcsOrigin::on_stock_point(&j.0, Some("Setup3"), [0, 0, 0], Location::default().rot).expect("the corner");
    j.1.execute(&j.0, cmd);
    format!("Z {:.3}", posting::wcs_context(&j.0, Some("Setup3")).1[2])
}

/// A carve down to Z 1, 1 mm under the metal of Setup3.
pub(super) fn a_carve_under_the_metal() -> String {
    if carve(1.0).contains("is under the stock bottom") { "refused".into() } else { "made".into() }
}

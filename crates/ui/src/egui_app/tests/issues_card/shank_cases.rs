//! The measured cases of a cut deeper than the flutes (21 Dec): a contour 34 mm
//! deep with a 10 mm mill that has 15 mm of flutes, through the real generator
//! and the real post. The row's way out must be one that works.
//! Gate map: covers ui::egui_app::issues_card (causes, op_rows).
//! Provenance: our own cases; no HSMWorks material involved.

use camcraft_app::commands::{DxfOptions, ImportDxf};
use camcraft_app::operation::{FeatureSel, GeoSel, Height, HeightReference, OpParams, OpType};
use camcraft_app::tools::Tool;
use camcraft_app::{machining2d::{Lead, Side}, sketch, stock::StockShape};

use super::*;
use crate::egui_app::issues_card::causes::STEPDOWN_FIELD;
use crate::egui_app::issues_card::rows::{Fix, IssueRow, collect};
use crate::operation_state::Word;

fn dxf() -> String {
    let (x, y) = (20.0, 15.0);
    format!(
        "0\nSECTION\n2\nHEADER\n9\n$INSUNITS\n70\n4\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n0\nLWPOLYLINE\n8\ncut\n90\n4\n70\n1\n10\n{}\n20\n{}\n10\n{x}\n20\n{}\n10\n{x}\n20\n{y}\n10\n{}\n20\n{y}\n0\nENDSEC\n0\nEOF\n",
        -x, -y, -y, -x
    )
}

/// The word, the row and the post of a 34 mm deep contour.
fn case(stepdown: f64, shank_d: f64) -> (Word, Option<IssueRow>, bool) {
    let mut st = State::new();
    st.run(CommandKind::SetStock { shape: StockShape::Box { dx: 80.0, dy: 60.0, dz: 40.0 }, pos: [0.0; 3], yaw_deg: 0.0 });
    let plate = ImportDxf::from_bytes(&st.world, None, "plate.dxf", dxf().as_bytes(), &DxfOptions::default()).expect("dxf");
    st.history.execute(&st.world, plate);
    let chain = sketch::find(&st.world, "plate").expect("sketch").1.data.chains().by_layer("cut")[0].id();
    let base = camcraft_app::tools::catalog().into_iter().find(|(n, _)| *n == "EM-1000-4FL").expect("tool").1;
    let tool = Tool { diameter: 10.0, corner_r: 0.0, flute_len: 15.0, shank_d, shank_len: 35.0, holder_d: 40.0, holder_len: 40.0, ..base };
    st.history.execute(&st.world, camcraft_app::commands::AddTool::new(&st.world, "T", tool).expect("tool"));
    let at = |v| Height::of(HeightReference::TopOfStock, v);
    let mut params = camcraft_app::operation::seed_params(OpType::Contour.ordinal());
    if let OpParams::Contour { clearance_z, retract_z, top_z, bottom_z, stepdown: step, lead, side, .. } = &mut params {
        (*clearance_z, *retract_z, *top_z, *bottom_z) = (at(20.0), at(10.0), at(0.0), at(-34.0));
        (*step, *lead, *side) = (stepdown, Lead::None, Side::Outside);
    }
    let src = SrcRef::Selection(vec![GeoSel { entity: "plate".into(), feature: FeatureSel::SketchChain(chain) }]);
    st.run(CommandKind::CreateOperation { name: "O1".into(), tool: "T".into(), src, params });
    st.run(CommandKind::GenerateOperation("O1".into()));
    st.settle();
    let e = model::find_by_name(&st.world, "O1").expect("op");
    let word = crate::operation_state::OperationState::of(&st.world, &e).word;
    let row = collect(&st).into_iter().find(|r| r.op.as_deref() == Some("O1"));
    (word, row, camcraft_app::posting::post_setup_unwritten(&st.world).is_ok())
}

/// A: steps within the flutes and a shank of the cutter's diameter. It posts,
/// and no row speaks of the flutes.
#[test]
fn a_deep_cut_in_small_steps_posts_without_a_row() {
    let (word, row, posts) = case(10.0, 10.0);
    assert!(posts);
    assert_eq!(word, Word::UpToDate);
    assert!(row.is_none_or(|r| r.say.quiet && r.cause.contains("flute length")), "a quiet row at most");
}

/// C and E: a step deeper than the flutes is refused, also with a shank thinner
/// than the cutter. The way out is the stepdown.
#[test]
fn a_step_deeper_than_the_flutes_sends_to_the_stepdown() {
    for (stepdown, shank_d) in [(34.0, 10.0), (20.0, 9.0)] {
        let (word, row, posts) = case(stepdown, shank_d);
        let row = row.expect("a row");
        assert!(!posts && word == Word::PostRefused && row.say.stops);
        assert_eq!(row.title(), "O1: the shank of T goes into uncut stock (flutes 15 mm, the cut is 34 mm deep).");
        assert!(row.subtitle().contains("take steps of at most 15 mm, or use longer flutes"), "{}", row.subtitle());
        assert!(!row.subtitle().contains("neck"), "a neck does not help here: {}", row.subtitle());
        assert_eq!(row.fix, Fix::Field("O1".into(), STEPDOWN_FIELD));
    }
}

/// F1: a shank wider than the cutter, also in small steps. The way out is the
/// tool, or a wider channel.
#[test]
fn a_wide_shank_sends_to_the_tool() {
    let (word, row, posts) = case(10.0, 12.0);
    let row = row.expect("a row");
    assert!(!posts && word == Word::PostRefused);
    assert!(row.subtitle().contains("give the tool a neck, or clear the stock wider first"), "{}", row.subtitle());
    assert!(!row.subtitle().contains("steps"), "smaller steps do not help here: {}", row.subtitle());
    assert_eq!(row.fix.label(), "Choose tool");
}

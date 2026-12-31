//! #897: the stock atom of a spot drill (its point cone, the drill flag)
//! and the center drill's refusal by name.
//! Provenance: our own tests over cone trigonometry.

use super::*;
use crate::tools::{ToolKind, catalog};

fn mapped(kind: ToolKind, angle: f64) -> NcTool {
    let mut tool = catalog().into_iter().find(|(n, _)| *n == "DR-0600").map(|(_, t)| t).expect("catalog drill");
    tool.kind = kind;
    tool.tip_angle = angle;
    tool.flute_len = 12.0;
    if kind == ToolKind::CenterDrill {
        tool.tip_diameter = 2.0;
        tool.width = 3.0;
    }
    NcTool { number: 3, name: "SP".into(), installed: Installed::plain(&tool), tool, source: NcToolSource::Explicit }
}

#[test]
fn a_spot_drill_sweeps_its_point_cone_as_a_drill() {
    let a = atom(&mapped(ToolKind::SpotDrill, 90.0)).expect("a spot drill has an atom");
    assert!(a.drill && !a.ball, "a pointed drill");
    assert!((a.cone.expect("cone") - 1.0).abs() < 1e-12, "cot(45) = 1: {:?}", a.cone);
    let a = atom(&mapped(ToolKind::SpotDrill, 120.0)).expect("120");
    assert!((a.cone.expect("cone") - 1.0 / 60.0_f64.to_radians().tan()).abs() < 1e-12, "{:?}", a.cone);
    // A point that draws no cone is refused by name.
    let bad = atom(&mapped(ToolKind::SpotDrill, 0.0)).err().expect("no cone");
    assert!(bad.contains("spot drill") && bad.contains("no sane cone"), "{bad}");
}

#[test]
fn a_center_drill_is_refused_by_name() {
    let why = atom(&mapped(ToolKind::CenterDrill, 60.0)).err().expect("no check reads its pilot");
    assert!(why.contains("T3 'SP'") && why.contains("center drill is not cut yet"), "{why}");
}

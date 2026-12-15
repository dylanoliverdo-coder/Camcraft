//! Open drawn chain refusal pins for 2D Chamfer (#5621, refusal 1).
//! Gate map: covers app::operation (chamfer_sketch, generate).
//! Provenance: synthetic ASCII DXF open polyline, the reporter's three-sided edge.

use super::*;

/// An open polyline along three sides of the 40 x 30 rim (the issue's
/// `open_edge.dxf`, scaled to the fixture's stock).
fn open_edge_dxf() -> &'static str {
    "0\nSECTION\n2\nHEADER\n9\n$INSUNITS\n70\n4\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n\
     0\nLWPOLYLINE\n8\nrim\n90\n4\n70\n0\n10\n-20\n20\n-15\n10\n20\n20\n-15\n\
     10\n20\n20\n15\n10\n-20\n20\n15\n0\nENDSEC\n0\nEOF\n"
}

fn refusal(tag: &str, dxf: &str) -> String {
    let (_dir, world, _history) = fixture(tag, dxf, chamfer_params());
    let refusal = GenerateOperation::new(&world, "Break").err()
        .expect("an open drawn chain must be refused, never cut without a side").to_string();
    let entity = model::find_by_name(&world, "Break").expect("operation");
    assert!(model::toolpath_of(&world, &entity).is_none(), "a refused chain leaves no path");
    refusal
}

#[test]
fn an_open_drawn_chain_is_refused_with_what_to_change() {
    let text = refusal("open-chain-refusal", open_edge_dxf());
    assert!(text.contains("is an open sketch chain"), "{text}");
    // Why: a drawn open chain gives no material side.
    assert!(text.contains("no material side"), "{text}");
    // What to change: the two selections that do cut an open edge.
    assert!(text.contains("pick that edge on the model"), "{text}");
    assert!(text.contains("close the drawn chain"), "{text}");
}

#[test]
fn an_open_chain_next_to_a_closed_one_still_refuses_the_whole_selection() {
    let mixed = open_edge_dxf().replace("0\nENDSEC\n0\nEOF\n",
        "0\nCIRCLE\n8\nrim\n10\n0\n20\n0\n40\n5\n0\nENDSEC\n0\nEOF\n");
    let text = refusal("open-chain-mixed", &mixed);
    assert!(text.contains("is an open sketch chain") && text.contains("pick that edge on the model"), "{text}");
}

//! Unit tests for `cutting` (#5172 split to keep `cutting.rs` under 400 lines).

use super::*;

fn made_up_tool(kind: ToolKind, diameter: f64) -> Tool {
    let mut t = crate::tools::catalog()
        .into_iter()
        .find(|(n, _)| *n == "EM-0600-4FL")
        .map(|(_, t)| t)
        .expect("catalog entry");
    t.kind = kind;
    t.diameter = diameter;
    t.flutes = Some(4);
    t.tool_material = Some(ToolMaterial::Carbide);
    t
}

#[test]
fn compute_refuses_non_positive_or_non_finite_diameter() {
    let machine = crate::machine::Machine { spindle_max: Some(12_000.0), ..Default::default() };
    for d in [0.0, -0.0, -6.0, f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        for (kind, mat) in [(ToolKind::EndMill, WorkMaterial::Aluminium6061), (ToolKind::Taper, WorkMaterial::Softwood)] {
            let tool = made_up_tool(kind, d);
            for m in [None, Some(&machine)] {
                let err = compute("EM-BAD-D", &tool, 4, ToolMaterial::Carbide, mat, None, m)
                    .expect_err("non-positive or non-finite diameter must be refused");
                assert!(err.contains("EM-BAD-D"), "missing tool name for {d}: {err}");
                assert!(err.contains("diameter"), "missing diameter word for {d}: {err}");
                assert!(err.contains(&d.to_string()), "missing diameter value {d}: {err}");
            }
        }
    }
}

#[test]
fn compute_refuses_subnormal_diameter_that_overflows_rpm() {
    let tool = made_up_tool(ToolKind::EndMill, 1e-320);
    let machine = crate::machine::Machine { spindle_max: Some(12_000.0), ..Default::default() };
    for m in [None, Some(&machine)] {
        let err = compute("EM-TINY-D", &tool, 4, ToolMaterial::Carbide, WorkMaterial::Aluminium6061, None, m)
            .expect_err("subnormal diameter overflowing rpm must be refused");
        assert!(err.contains("EM-TINY-D"), "missing tool name: {err}");
        assert!(err.contains("diameter"), "missing diameter word: {err}");
    }
}

#[test]
fn power_of_returns_none_for_non_positive_or_non_finite_diameter() {
    let slot_idx = crate::operation::KindInfo::ALL
        .iter()
        .position(|k| k.label == "Slot")
        .expect("slot kind");
    let params = crate::operation::seed_params(slot_idx);
    for d in [0.0, -6.0, f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        let tool = made_up_tool(ToolKind::EndMill, d);
        assert!(power_of(&params, &tool, WorkMaterial::Aluminium6061).is_none(), "expected None for {d}");
    }
}

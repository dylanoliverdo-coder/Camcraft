//! #6953: the one seed chain never panics and never seeds a helix wider
//! than the tool, for any tool diameter a tool can carry (tiny, zero,
//! negative, non-finite) and every operation kind. Provenance: our own
//! Prime Directive pins over `seed_for_tool`.

use super::*;
use crate::operation::{KindInfo, OpType};
use crate::tools::catalog;

fn helix_of(p: &OpParams) -> Option<f64> {
    match p {
        OpParams::Pocket { helix_radius, .. }
        | OpParams::Adaptive2D { helix_radius, .. }
        | OpParams::Offset2D { helix_radius, .. }
        | OpParams::Pocket3D { helix_radius, .. } => Some(*helix_radius),
        _ => None,
    }
}

fn base_tool() -> Tool {
    catalog().into_iter().find(|(n, _)| *n == "EM-1000-4FL").map(|(_, t)| t).expect("catalog tool")
}

const DIAMETERS: [f64; 12] =
    [0.01, 0.019, 0.0199, 1e-9, f64::MIN_POSITIVE, 0.0, -0.0, -1.0, f64::NAN, f64::INFINITY, f64::NEG_INFINITY, 0.02];

#[test]
fn seed_for_tool_takes_every_diameter_on_every_kind() {
    let world = crate::world::new_world();
    for kind in 0..KindInfo::ALL.len() {
        for d in DIAMETERS {
            let tool = Tool { diameter: d, ..base_tool() };
            let seeded = seed_params(kind);
            let mut params = seeded.clone();
            seed_for_tool(&world, &mut params, &tool);
            let r = d * 0.5;
            match helix_of(&params) {
                Some(h) if r.is_finite() && r > 0.0 => {
                    assert!(h > 0.0 && h <= r, "kind {kind}, diameter {d}: helix {h} outside (0, {r}]");
                }
                // A tool with no usable radius leaves the seed's helix alone.
                Some(h) => assert_eq!(Some(h), helix_of(&seeded), "kind {kind}, diameter {d}"),
                None => {}
            }
        }
    }
}

#[test]
fn a_tiny_tool_on_a_non_helix_kind_seeds_without_a_panic() {
    // Before #6953 the helix seed clamped before its kind check, so a
    // 0.01 mm tool panicked on a Contour or a Drill (`clamp(0.01, 0.005)`).
    for params in [seed_params(OpType::Contour as usize), seed_params(OpType::Drill as usize)] {
        let mut p = params.clone();
        seed_helix_for_tool(&mut p, 0.01);
        assert_eq!(p, params);
    }
}

#[test]
fn a_tool_radius_under_the_snap_takes_the_tool_radius() {
    let mut p = seed_params(OpType::Pocket as usize);
    seed_helix_for_tool(&mut p, 0.01);
    assert_eq!(helix_of(&p), Some(0.005));
    seed_helix_for_tool(&mut p, 10.0);
    assert_eq!(helix_of(&p), Some(2.0));
}

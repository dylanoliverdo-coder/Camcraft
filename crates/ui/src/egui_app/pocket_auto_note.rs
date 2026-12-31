//! The note that explains what `PocketStrategy::Auto` will generate (split out of `params_page.rs` to keep it short).
//! Provenance: our own page law; no vendor material.

use super::*;

/// The note explaining what `PocketStrategy::Auto` will generate: when rest
/// machining is on in the draft, generation resolves `Auto` via `rest_strategy`
/// rather than the pocket's outline.
pub(super) fn pocket_auto_note(
    world: &World,
    name: &str,
    op: Option<&camcraft_app::schema::Operation>,
    stepover: f64,
    rest_on: bool,
) -> String {
    let pick = "Auto picks the shape from the pocket's outline at generate.";
    if rest_on {
        return match camcraft_app::machining2d::rest_strategy(PocketStrategy::Auto) {
            Ok(PocketStrategy::Waterline) => {
                "Auto -> Waterline: rest machining cuts concentric rings along each rest area."
            }
            Ok(PocketStrategy::OffsetRings) => {
                "Auto -> Offset rings: rest machining uses concentric rings along each rest area."
            }
            Ok(PocketStrategy::Zigzag) => {
                "Auto -> Zigzag: rest machining fills each rest area with back-and-forth rows."
            }
            Ok(PocketStrategy::Adaptive) => {
                "Auto -> Adaptive: rest machining clears each rest area with adaptive passes."
            }
            Ok(PocketStrategy::Auto) | Err(_) => pick,
        }
        .into();
    }
    let Some(o) = op else {
        return pick.into();
    };
    // #2201: the kept region, built only when the operation changes.
    let region = crate::frame_memo::region_of(world, name, o).unwrap_or_default();
    let diameter = model::find_by_name(world, &o.tool)
        .as_ref()
        .and_then(|t| model::tool_of(world, t))
        .map_or(6.0, |t| t.diameter);
    let outer: Vec<camcraft_app::geo2d::Point2> = region
        .loops()
        .iter()
        .max_by(|a, b| a.area().abs().total_cmp(&b.area().abs()))
        .map(|l| l.points().to_vec())
        .unwrap_or_default();
    if outer.is_empty() {
        return pick.into();
    }
    match PocketStrategy::Auto.resolve(&outer, stepover, diameter, ARC_FIT_TOL) {
        PocketStrategy::Waterline => {
            "Auto -> Waterline: the outline is round and the rings reach every band.".into()
        }
        _ => "Auto -> Zigzag: rings would not suit this outline.".into(),
    }
}

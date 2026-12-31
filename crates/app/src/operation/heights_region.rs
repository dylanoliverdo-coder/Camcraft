//! Region-level Z resolution (split from `operation/heights.rs`).

use super::*;

/// The Z the operation's region lives at, resolved: the section/stadium
/// plane for the depth kinds, the skim (or first stage) plane for Face.
/// Tilted heights use the generation fold coordinate, not setup Z.
/// None when the reference has no source or the tilt has no direction.
#[must_use]
pub fn region_z(
    world: &flecs_ecs::prelude::World,
    setup: Option<&str>,
    src: Option<&SrcRef>,
    params: &OpParams,
) -> Option<f64> {
    let frame = OpFrame::new(setup.map(str::to_owned), params.tilt()).checked_frame().ok()?;
    let resolve = |h| fold_height(world, setup, src, frame.as_ref(), h);
    match params {
        OpParams::Face { top_z, cut_z, .. } => top_z
            .map(resolve)
            .unwrap_or_else(|| resolve(*cut_z)),
        OpParams::Contour { top_z, .. }
        | OpParams::Pocket { top_z, .. }
        // The roughing twins name the pocket's high station (M2.4 A),
        // and so do the circular ladder and the engrave ride; the
        // chamfer's top plane is the authored edge plane - the ride's
        // only height; the virtual tip follows from its cone band.
        | OpParams::Adaptive2D { top_z, .. }
        | OpParams::Offset2D { top_z, .. }
        | OpParams::VCarve { top_z, .. }
        | OpParams::Engrave { top_z, .. }
        | OpParams::Chamfer2D { top_z, .. }
        | OpParams::Circular { top_z, .. }
        | OpParams::Slot { top_z, .. }
        | OpParams::TrochoidalSlot { top_z, .. }
        | OpParams::Trace { top_z, .. }
        | OpParams::Drill { top_z, .. }
        | OpParams::Pocket3D { top_z, .. }
        | OpParams::Finish3D { top_z, .. }
        | OpParams::Contour5D { top_z, .. }
        | OpParams::Parallel5D { top_z, .. }
        | OpParams::Swarf { top_z, .. }
        | OpParams::AdvancedSwarf { top_z, .. }
        | OpParams::RotaryContour { top_z, .. }
        | OpParams::RotaryParallel { top_z, .. }
        | OpParams::RotaryOffset { top_z, .. }
        | OpParams::MultiAxisRough { top_z, .. }
        | OpParams::Flow5D { top_z, .. }
        | OpParams::MultiAxisContour { top_z, .. }
        | OpParams::Facing { top_z, .. }
        | OpParams::ProfileRough { top_z, .. }
        | OpParams::ProfileFinish { top_z, .. }
        | OpParams::GrooveRough { top_z, .. }
        | OpParams::GrooveFinish { top_z, .. }
        | OpParams::Part { top_z, .. }
        | OpParams::Threading { top_z, .. }
        // The contour windows name the same high station (M5.2 E).
        | OpParams::Chamfering { top_z, .. }
        | OpParams::TaperTurning { top_z, .. }
        // The form window names the same high station (M5.2 E2), and
        // so does the bore's (M5.2 F).
        | OpParams::MultiPassTurning { top_z, .. }
        | OpParams::FormTurning { top_z, .. }
        | OpParams::BoringTurning { top_z, .. }
        // The holes' entry plane names the same station (M2.4 C).
        | OpParams::Bore { top_z, .. }
        | OpParams::Thread { top_z, .. }
        // The deburr window's ceiling names the same high station:
        // the ride's tips stand at or below it (M2.5 E B).
        | OpParams::Deburr { top_z, .. } | OpParams::MultiAxisDeburr { top_z, .. } => resolve(*top_z),
        // The flow band has no section plane (#2826): the picks bound
        // its extent, so the shadow draws at no one level.
        // The guided passes run the axial extent (#6462): no one level.
        OpParams::RotaryFlow { .. } | OpParams::RotaryGuided { .. } => None,
        // The probe's station is its expected contact (#108).
        OpParams::Probe { target, .. } => Some(target[2]),
        // The plasma cut rides the plate's top (#670).
        OpParams::PlasmaProfile(p) => resolve(p.top_z),
        // The waterjet cut rides the sheet's top (#1883).
        OpParams::WaterjetProfile(p) => resolve(p.top_z),
        OpParams::LaserProfile(p) => resolve(p.top_z),
        // #4587: the circles are read on the plate's top.
        OpParams::CenterPunch(p) => resolve(p.top_z),
        // The wire's profile is read on the workpiece's top (#532).
        OpParams::WireContour(p) => resolve(p.top_z),
        // The electrode enters at the work top (#541).
        OpParams::SinkerBurn(p) | OpParams::SinkerSideBurn(crate::operation::SinkerSideBurnOp { burn: p, .. }) => resolve(p.top_z),
        // #1444: the material top over the slot.
        OpParams::SlotUndercut(p) => resolve(p.top_z),
    }
}

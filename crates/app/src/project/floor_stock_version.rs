//! Conditional project-file version step for floor stock (#4718) and
//! conditional-version normalization on project load.

use super::file::{
    COARSE_CAUSE_PROJECT_VERSION, CONTOUR_FINISH_PROJECT_VERSION, MODEL_GROUP_PROJECT_VERSION,
    PART_IN_SPINDLE_PROJECT_VERSION, PREDRILLED_ONLY_PROJECT_VERSION, PROJECT_VERSION,
    RETRACT_FEED_PROJECT_VERSION, TRUNNION_MOUNT_PROJECT_VERSION, WCS_FROM_PIVOT_PROJECT_VERSION,
};
use super::{ParamsDto, ProjectFile};

/// v98 (#4718), conditional: an operation has nonzero floor stock.
/// An older reader must refuse the file, since dropping the allowance
/// changes the regenerated cut depth. Zero keeps the earlier format. A
/// floor-stock file has the current PROJECT_VERSION shape plus the key,
/// and may also hold the records of the other conditional steps
/// (`apply.rs`). The step stands above v97 (#5455's WCS-from-pivot step) so
/// that every earlier conditional reader refuses a floor-stock file while
/// preserving the v92 gap.
pub const FLOOR_STOCK_PROJECT_VERSION: u32 = 98;
const _: () = assert!(
    FLOOR_STOCK_PROJECT_VERSION > WCS_FROM_PIVOT_PROJECT_VERSION
        && FLOOR_STOCK_PROJECT_VERSION > super::shared_geometry_dto::SHARED_GEOMETRY_PROJECT_VERSION
        && FLOOR_STOCK_PROJECT_VERSION > COARSE_CAUSE_PROJECT_VERSION
        && FLOOR_STOCK_PROJECT_VERSION > PREDRILLED_ONLY_PROJECT_VERSION
        && FLOOR_STOCK_PROJECT_VERSION > RETRACT_FEED_PROJECT_VERSION
        && FLOOR_STOCK_PROJECT_VERSION > MODEL_GROUP_PROJECT_VERSION
        && FLOOR_STOCK_PROJECT_VERSION > CONTOUR_FINISH_PROJECT_VERSION
        && FLOOR_STOCK_PROJECT_VERSION > TRUNNION_MOUNT_PROJECT_VERSION,
    "the floor stock step of #4718 must stand above every other conditional step"
);
// v98 is not the next ladder number. If PROJECT_VERSION moves, a v98 file
// (the v88 shape plus the key) would read as the new version and skip its
// migrations. Stop the build so that a person maps v98 again.
const _: () = assert!(
    PROJECT_VERSION == 88,
    "v98 (#4718) reads as the v88 shape: map the floor stock step again when PROJECT_VERSION moves"
);

pub(super) const fn newest_above(geometry: u32) -> u32 {
    let pivot = if WCS_FROM_PIVOT_PROJECT_VERSION > geometry {
        WCS_FROM_PIVOT_PROJECT_VERSION
    } else {
        geometry
    };
    if FLOOR_STOCK_PROJECT_VERSION > pivot {
        FLOOR_STOCK_PROJECT_VERSION
    } else {
        pivot
    }
}

/// Map conditional project-file versions above [`PROJECT_VERSION`] onto the
/// current shape so the DTOs read their optional records natively.
pub(super) fn normalize_conditional_versions(file: &mut ProjectFile) {
    // #4718: the floor stock step (v98) adds one optional key to the current
    // project shape, which the DTOs read natively. Such a file may also hold
    // the v91, v93, v94, v95, v96 and v97 records, which the DTOs read
    // natively too.
    if file.version == FLOOR_STOCK_PROJECT_VERSION && FLOOR_STOCK_PROJECT_VERSION > PROJECT_VERSION {
        file.version = PROJECT_VERSION;
    }
    // #5455: the WCS-from-pivot step (v97) adds one setup key to the current
    // project shape; read it natively. It stands above #5985's v96: such a
    // file may also hold the shared geometry rows, which the DTOs read
    // natively too.
    if file.version == WCS_FROM_PIVOT_PROJECT_VERSION
        && WCS_FROM_PIVOT_PROJECT_VERSION > PROJECT_VERSION
    {
        file.version = PROJECT_VERSION;
    }
    // #5985: the shared geometry step (v96) adds geometry rows to the
    // current project shape; read them natively. Such a file may also hold
    // the v91, v93, v94 and v95 records, which the DTOs read natively too.
    if file.version == super::shared_geometry_dto::SHARED_GEOMETRY_PROJECT_VERSION
        && super::shared_geometry_dto::SHARED_GEOMETRY_PROJECT_VERSION > PROJECT_VERSION
    {
        file.version = PROJECT_VERSION;
    }
    // #4670: the coarse_cause step (v95) adds one optional key to EntityDto;
    // read it natively.
    if file.version == COARSE_CAUSE_PROJECT_VERSION && COARSE_CAUSE_PROJECT_VERSION > PROJECT_VERSION {
        file.version = PROJECT_VERSION;
    }
    // #1449: the pre-drilled only step (v94) adds one approach key to the
    // current project shape; read it natively. Such a file may also hold
    // the v93 retract-feed key, which the DTOs read natively too.
    if file.version == PREDRILLED_ONLY_PROJECT_VERSION
        && PREDRILLED_ONLY_PROJECT_VERSION > PROJECT_VERSION
    {
        file.version = PROJECT_VERSION;
    }
    // #4596: the model group step adds group rows to the current project
    // shape; read them natively.
    if file.version == MODEL_GROUP_PROJECT_VERSION && MODEL_GROUP_PROJECT_VERSION > PROJECT_VERSION {
        file.version = PROJECT_VERSION;
    }
    // #4303: the finish step adds records to the current project shape.
    // Read them natively, without sending the file through older migrations.
    if file.version == CONTOUR_FINISH_PROJECT_VERSION
        && CONTOUR_FINISH_PROJECT_VERSION > PROJECT_VERSION
    {
        file.version = PROJECT_VERSION;
    }
    // #4719: the retract-feed step adds one optional key to the current
    // project shape, which the DTOs read natively.
    if file.version == RETRACT_FEED_PROJECT_VERSION && RETRACT_FEED_PROJECT_VERSION > PROJECT_VERSION {
        file.version = PROJECT_VERSION;
    }
    // #3406: v86 adds spindle mode to the v85 shape; read the mode
    // natively while retaining the existing migrations for older files.
    if file.version == PART_IN_SPINDLE_PROJECT_VERSION
        && PART_IN_SPINDLE_PROJECT_VERSION > PROJECT_VERSION
    {
        file.version = PROJECT_VERSION;
    }
    // #3592: v89 adds the setup's trunnion mount to the v88 shape; the keys
    // are read natively.
    if file.version == TRUNNION_MOUNT_PROJECT_VERSION
        && TRUNNION_MOUNT_PROJECT_VERSION > PROJECT_VERSION
    {
        file.version = PROJECT_VERSION;
    }
}

impl ParamsDto {
    /// Does the stored form need a reader that supports floor stock?
    pub(crate) fn has_nonzero_floor_stock(&self) -> bool {
        matches!(
            self,
            Self::Face { floor_stock, .. }
                | Self::Contour { floor_stock, .. }
                | Self::Pocket { floor_stock, .. }
                if *floor_stock != 0.0
        )
    }
}

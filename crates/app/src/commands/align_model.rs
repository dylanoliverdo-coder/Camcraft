//! `AlignModelToZPlane` (#4565): turn ONE model so a picked flat face
//! looks along the setup's -Z (face down) or +Z (face up), and
//! optionally set that face on setup Z = 0. The Model page's "Align to Z
//! plane" and the MCP `align_model_to_z_plane` tool both build this one
//! command.
//!
//! Provenance: our own design over plain datum-face practice (stand a
//! part on a datum face); the solve is `crate::pick::model_plane`. No
//! vendor material consulted.
//!
//! ## The laws this command keeps
//!
//! - **It owns the solved pose.** The solve runs once, at construction
//!   (`crate::pick::align_model_to_z`); a refusal builds no command and
//!   reaches no history. `apply` and `invert` are pure writes.
//! - **It writes through `MoveModel`.** The model and stock writes, the
//!   stock-follow law, the stale operation stamps and the fixture-clash
//!   warning are `MoveModel`'s, not a second copy: stock made from the
//!   model, or the stock of a one-part document, follows; shared stock
//!   in a document with several parts stays.
//! - **It never writes the setup.** `AlignPartToSetup` (#326) stores one
//!   transform for every part; this command reads that transform and
//!   moves one model only.

use flecs_ecs::prelude::World;

use crate::commands::{Command, CommandError, MoveModel};
use crate::operation::GeoSel;
use crate::pick::{ModelLay, align_model_to_z};
use crate::schema::Location;

/// Align one model's picked face to a setup's Z plane: one undo step.
pub struct AlignModelToZPlane {
    inner: MoveModel,
    pose: Location,
    setup: Option<String>,
    target: [f64; 3],
}

impl AlignModelToZPlane {
    /// Solve and validate. `setup` of `None` is the active setup. Every
    /// refusal names itself and nothing is written.
    pub fn new(
        world: &World,
        model: &str,
        setup: Option<&str>,
        picks: &[GeoSel],
        lay: ModelLay,
    ) -> Result<Self, CommandError> {
        let solved = align_model_to_z(world, model, setup, picks, lay).map_err(CommandError::Invalid)?;
        // `MoveModel` validates the pose again, snapshots the previous
        // one, decides which stock follows, and runs the clash check.
        let inner = MoveModel::new(world, model, solved.pose)?;
        Ok(Self { pose: inner.target(), inner, setup: solved.setup, target: solved.target })
    }

    /// The model's solved pose in the document frame, as it is stored.
    #[must_use]
    pub fn pose(&self) -> Location {
        self.pose
    }

    /// The setup whose frame the solve ran in (`None`: no setups).
    #[must_use]
    pub fn setup(&self) -> Option<&str> {
        self.setup.as_deref()
    }

    /// The setup-frame direction the picked face's outside now looks along.
    #[must_use]
    pub fn target_normal(&self) -> [f64; 3] {
        self.target
    }

    /// The fixture-clash warning of the move (`MoveModel::warning`).
    #[must_use]
    pub fn warning(&self) -> Option<&str> {
        self.inner.warning()
    }

    /// The stock that follows the model (`MoveModel::following_stock`).
    pub fn following_stock(&self) -> impl Iterator<Item = &str> {
        self.inner.following_stock()
    }
}

impl Command for AlignModelToZPlane {
    fn apply(&self, world: &World) {
        self.inner.apply(world);
    }

    fn invert(&self, world: &World) {
        self.inner.invert(world);
    }
}

//! The saved arc plane of a CL move and its engine plane. Provenance: our
//! own `.camproj` JSON (RS-274 G17/G18/G19 planes).

use super::{ArcPlane, ArcPlaneDto};

impl ArcPlaneDto {
    pub(super) fn is_xy(&self) -> bool {
        *self == ArcPlaneDto::Xy
    }

    pub(super) fn from_plane(p: ArcPlane) -> Self {
        match p {
            ArcPlane::Xy => ArcPlaneDto::Xy,
            ArcPlane::Xz => ArcPlaneDto::Xz,
            ArcPlane::Yz => ArcPlaneDto::Yz,
        }
    }

    pub(super) fn to_plane(self) -> ArcPlane {
        match self {
            ArcPlaneDto::Xy => ArcPlane::Xy,
            ArcPlaneDto::Xz => ArcPlane::Xz,
            ArcPlaneDto::Yz => ArcPlane::Yz,
        }
    }
}

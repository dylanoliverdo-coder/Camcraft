//! A 3+2 tilt from a picked face (#6918): one flat face of a part gives
//! its outward normal in the operation's setup frame, and the normal
//! gives the Tool axis A and Tool axis B that stand the tool square to
//! the face (`cl::tilt_letters`, the exact inverse of the frame the
//! letters command). The plane origin is not read and not written: the
//! pick sets the direction only. Pure: nothing here writes the world.
//!
//! The face is read with the shared face reader of the plane lay
//! (`plane::datum_of`), so the edge, vertex, curved, degenerate, no-area,
//! fixture and inside-out or open shell refusals are the same words.
//!
//! Provenance: our own design over plain 3+2 practice (index the tool
//! square to a datum face); the letters are our `cl::pose` law. No vendor
//! material consulted.

use flecs_ecs::prelude::World;

use crate::operation::GeoSel;
use crate::setup_align;

use super::align::{dot, sub};
use super::plane::datum_of;

/// The tilt that one picked face asks for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FaceTilt {
    /// Tool axis A (degrees, -90..90).
    pub a_deg: f64,
    /// Tool axis B (degrees, -180..180; the face opposite the top is 180).
    pub b_deg: f64,
    /// The face's outward unit normal in the setup frame: the tool axis.
    pub normal: [f64; 3],
    /// The face's area-weighted centroid in the setup frame (mm).
    pub anchor: [f64; 3],
}

impl FaceTilt {
    /// How far the face lies from `origin` along the tool axis (mm): the
    /// face's height in the tilted plane whose origin is `origin`.
    #[must_use]
    pub fn height_above(&self, origin: [f64; 3]) -> f64 {
        dot(sub(self.anchor, origin), self.normal)
    }
}

/// The tilt that stands the tool square to the one flat face in `picks`,
/// read in the frame of the setup `setup` declares (`None`: the first
/// setup, the implicit-setup law of `crate::setup`) - the frame a tilted
/// operation of that setup machines in. Every refusal names the pick.
pub fn tilt_from_face(world: &World, setup: Option<&str>, picks: &[GeoSel]) -> Result<FaceTilt, String> {
    let datum = datum_of(world, picks)?;
    let datum = datum.through(setup_align::alignment(world, setup).unwrap_or_default());
    let what = picks.first().map_or_else(|| "the face".to_owned(), |g| super::geo_label(world, g));
    let [a_deg, b_deg] = crate::cl::tilt_letters(datum.normal)
        .ok_or_else(|| format!("{what} gives no tool direction - pick another flat face"))?;
    Ok(FaceTilt { a_deg, b_deg, normal: datum.normal, anchor: datum.anchor })
}

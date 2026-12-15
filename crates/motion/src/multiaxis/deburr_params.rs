//! The Multi-Axis Deburr's numbers (#1894) and the steel above its cone
//! as the clearance laws sweep it (#5637): coaxial bands, the
//! stepped-cylinder reading of a solid of revolution (machine-tool
//! handbooks). Our own design notes; no vendor material consulted.
//!
//! The laws here:
//! - **Bands when they are given.** A holder with an outline is swept
//!   band by band ([`SteelBands`]), each band at its own height and
//!   radius. The two cylinders of [`Shank`] are swept only when no bands
//!   are given, exactly as before.
//! - **Never smaller than the caller's bands.** A band is read as it is
//!   given: no band is dropped, narrowed or shortened here. A band with a
//!   non-finite or negative number fails closed in each sweep.

use crate::finishing3d::DeburrParams;
use crate::geometry::{Point3, Triangle};
use crate::machining2d::GenError;

use super::avoid::Shank;
use super::deburr_axis::MAX_TILT_CAP_DEG;
use super::deburr_pose::DeburrAxisMode;

/// The most bands one [`SteelBands`] holds: a drawn shank's bands and a
/// holder outline's bands with its carried shank band
/// (`camcraft_tools::holder_profile::MAX_BANDS`, twice, plus one).
pub const STEEL_BANDS_CAP: usize = 65;

/// The judged shank and holder as coaxial bands `(bottom above the tip,
/// radius, length)` - fixed capacity, so the parameters stay `Copy`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SteelBands {
    n: usize,
    b: [(f64, f64, f64); STEEL_BANDS_CAP],
}

impl SteelBands {
    /// The bands as given, or `None` for more than [`STEEL_BANDS_CAP`]:
    /// the caller then keeps the enclosing cylinders, which can only
    /// over-report.
    #[must_use]
    pub fn new(bands: &[(f64, f64, f64)]) -> Option<Self> {
        if bands.len() > STEEL_BANDS_CAP {
            return None;
        }
        let mut out = Self { n: bands.len(), b: [(0.0, 0.0, 0.0); STEEL_BANDS_CAP] };
        for (slot, band) in out.b.iter_mut().zip(bands) {
            *slot = *band;
        }
        Some(out)
    }

    /// The bands, in the order given.
    #[must_use]
    pub fn bands(&self) -> &[(f64, f64, f64)] {
        &self.b[..self.n]
    }
}

/// The steel one ride sweeps above the cone: where the flutes end, and
/// each band `(bottom above the tip, radius, length)`.
#[derive(Clone, Debug)]
pub(super) struct Steel {
    pub flute_len: f64,
    pub bands: Vec<(f64, f64, f64)>,
}

impl Steel {
    /// The two cylinders of `sh`: the shank on the flutes, the holder on
    /// the shank.
    pub(super) fn of_shank(sh: &Shank) -> Self {
        Self {
            flute_len: sh.flute_len,
            bands: vec![(sh.flute_len, sh.shank_r, sh.shank_len), (sh.flute_len + sh.shank_len, sh.holder_r, sh.holder_len)],
        }
    }
}

/// One multi-axis Deburr ride's numbers.
#[derive(Clone, Copy, Debug)]
pub struct AxisDeburrParams {
    /// The 3D Deburr's numbers: width, cone, window, feeds, filters,
    /// the unreachable-edge policy and the break size.
    pub base: DeburrParams,
    pub mode: DeburrAxisMode,
    /// Forward lean of the axis along the travel, degrees.
    pub lead_deg: f64,
    /// Backward lean of the axis along the travel, degrees.
    pub lag_deg: f64,
    /// The most the axis may turn off the edge's natural pose, degrees.
    pub max_tilt_deg: f64,
    /// The cone's largest diameter, mm: it sets the flank length.
    pub tool_diameter: f64,
    /// The physical shank and holder; `None` checks the cone only.
    pub shank: Option<Shank>,
    /// #5637: the same shank and holder as its own outline's bands. When
    /// given, the ride sweeps these in place of the two cylinders of
    /// `shank`, which still states where the flutes end. `None` sweeps
    /// the two cylinders.
    pub bands: Option<SteelBands>,
    /// The line `Axis4` keeps every axis square to, unit, in the facets'
    /// frame (#3568: the mounted machine's tilting rotary). `Axis5`
    /// does not read it.
    pub rotary: Point3,
}

impl AxisDeburrParams {
    /// The steel the clearance laws sweep: the outline's bands when they
    /// are given, else the two cylinders. `None` checks the cone only.
    pub(super) fn steel(&self) -> Option<Steel> {
        let sh = self.shank.as_ref()?;
        Some(match &self.bands {
            Some(b) => Steel { flute_len: sh.flute_len, bands: b.bands().to_vec() },
            None => Steel::of_shank(sh),
        })
    }

    pub(super) fn validate(&self, facets: &[Triangle]) -> Result<(), GenError> {
        self.base.validate(facets)?;
        let fin = [self.lead_deg, self.lag_deg, self.max_tilt_deg, self.tool_diameter];
        if fin.iter().any(|v| !v.is_finite()) {
            return Err(GenError::Invalid("multi-axis deburr angles and tool diameter must be finite".into()));
        }
        // Bands with no shank would be read by no law: never silent.
        if self.bands.is_some() && self.shank.is_none() {
            return Err(GenError::Invalid("multi-axis deburr: holder bands need the shank that states the flute length".into()));
        }
        let len = self.rotary.x.hypot(self.rotary.y).hypot(self.rotary.z);
        if !(len.is_finite() && (len - 1.0).abs() <= 1e-9) {
            return Err(GenError::Invalid(format!("multi-axis deburr needs a unit Axis4 rotary axis, not {:?}", self.rotary)));
        }
        if self.tool_diameter <= 0.0 {
            return Err(GenError::Invalid("multi-axis deburr needs a tool diameter above zero".into()));
        }
        if !(0.0..=MAX_TILT_CAP_DEG).contains(&self.max_tilt_deg) {
            return Err(GenError::Invalid(format!(
                "multi-axis deburr max tilt must be 0 to {MAX_TILT_CAP_DEG} deg, not {}",
                self.max_tilt_deg
            )));
        }
        for (name, v) in [("lead", self.lead_deg), ("lag", self.lag_deg)] {
            if !(0.0..=MAX_TILT_CAP_DEG).contains(&v) {
                return Err(GenError::Invalid(format!("multi-axis deburr {name} must be 0 to {MAX_TILT_CAP_DEG} deg, not {v}")));
            }
        }
        if (self.lead_deg - self.lag_deg).abs() > self.max_tilt_deg {
            return Err(GenError::Invalid(format!(
                "multi-axis deburr lead minus lag ({} deg) is more than the max tilt ({} deg) - raise Max tilt or lower the lean",
                self.lead_deg - self.lag_deg,
                self.max_tilt_deg
            )));
        }
        Ok(())
    }
}

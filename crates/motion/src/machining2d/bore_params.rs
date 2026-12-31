//! Parameters and validation for standalone circular boring (`bore.rs`).

use crate::entry::{Entry3D, helix_radius_refusal};
use crate::geo2d::Point2;
use crate::geometry::Point3;
use crate::links::Links;

use super::super::bore_core::{CORE_TOL, MAX_BORE_RINGS, bore_ring_count, max_bore_diameter};
use super::super::bore_helix::{self, BoreStrategy};
use super::super::face::GenError;

/// One finished round hole the ride is paid to. `xy`/`radius` are the
/// model's wall; `floor_z` is where the rim's bottom edge stops.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BoreHole {
    pub xy: Point2,
    pub radius: f64,
    /// The material's entry surface at this hole.
    pub top_z: f64,
    /// The hole's floor.
    pub floor_z: f64,
    pub through: bool,
    /// The recognition folded a counterbore into this hole; the hidden
    /// ring is another operation's promise (declined below).
    pub stepped: bool,
}

impl BoreHole {
    fn all_finite(&self) -> bool {
        self.xy.x.is_finite()
            && self.xy.y.is_finite()
            && self.radius.is_finite()
            && self.top_z.is_finite()
            && self.floor_z.is_finite()
    }
}

/// The boring ride's numbers. One ladder per hole, holes hopped at
/// `retract_z` (or clearance) the way the pocket family hops islands.
#[derive(Clone, Debug, PartialEq)]
pub struct BoreParams {
    pub holes: Vec<BoreHole>,
    pub tool_diameter: f64,
    /// The cutter's corner radius: 0 for a square end mill, between 0
    /// and `tool_diameter / 2` for a bull nose, half the diameter for a
    /// ball. It sets how far the cutter reaches at a through hole's
    /// floor plane (#1556, [`bore_floor_reach`]).
    pub corner_radius: f64,
    /// Wall allowance: the rim stands `leave` short of the model's
    /// circle. `0.0` finishes to nominal.
    pub stock_to_leave: f64,
    /// Axial bite per level.
    pub stepdown: f64,
    /// Below-floor overtravel on through holes, the cycles' exit law.
    pub through_allowance: f64,
    pub clearance_z: f64,
    pub retract_z: Option<f64>,
    pub feed: f64,
    pub plunge_feed: f64,
    /// CCW (climb on the wall) when true.
    pub climb: bool,
    /// The rings' chord sagitta budget (#3756): the ride posts exact
    /// arcs, and the budget sizes the ring polygons the dives and the
    /// links are placed on.
    pub tolerance: f64,
    pub entry: Entry3D,
    pub helix_radius: f64,
    /// Rings (the ladder) or one helix per hole (#2830). A helical bore
    /// reads `stepdown` as its pitch (Z per turn) and ignores `entry`,
    /// `helix_radius` and the level links: it has one level.
    pub strategy: BoreStrategy,
    /// Level transitions and links (M11.2 C/D) within each hole's
    /// ladder; [`Links::PLANAR`] is every earlier bore.
    pub links: Links,
}

impl BoreParams {
    pub(in crate::machining2d) fn validate(&self) -> Result<(), GenError> {
        let mut finite = [
            self.tool_diameter,
            self.corner_radius,
            self.stock_to_leave,
            self.stepdown,
            self.through_allowance,
            self.clearance_z,
            self.feed,
            self.plunge_feed,
            self.tolerance,
            self.helix_radius,
        ]
        .into_iter()
        .all(f64::is_finite);
        finite &= self.retract_z.is_none_or(f64::is_finite);
        finite &= self.holes.iter().all(BoreHole::all_finite);
        if !finite {
            return Err(GenError::Invalid("parameters must be finite".into()));
        }
        if self.holes.is_empty() {
            return Err(GenError::Invalid("boring needs at least one hole".into()));
        }
        if self.tool_diameter <= 0.0 {
            return Err(GenError::Invalid("tool diameter must be positive".into()));
        }
        if self.corner_radius < 0.0 || self.corner_radius > self.tool_diameter * 0.5 + CORE_TOL {
            return Err(GenError::Invalid(format!(
                "a {:.3} mm corner radius does not fit a {:.3} mm cutter (0 up to half its diameter)",
                self.corner_radius, self.tool_diameter
            )));
        }
        if self.stock_to_leave < 0.0 || self.stepdown <= 0.0 || self.through_allowance < 0.0 {
            return Err(GenError::Invalid(
                "leave and through allowance must be non-negative, stepdown positive".into(),
            ));
        }
        if self.feed <= 0.0 || self.plunge_feed <= 0.0 || self.tolerance <= 0.0 {
            return Err(GenError::Invalid("feeds and tolerance must be positive".into()));
        }
        if self.clearance_z
            < self
                .holes
                .iter()
                .map(|h| h.top_z)
                .fold(f64::NEG_INFINITY, f64::max)
        {
            return Err(GenError::invalid_field("clearance plane below a hole entry", GenError::CLEARANCE_FIELD));
        }
        // The hop must clear the tops the ride crosses between holes.
        let top = self
            .holes
            .iter()
            .map(|h| h.top_z)
            .fold(f64::NEG_INFINITY, f64::max);
        if self.retract_z.is_some_and(|rz| rz < top) {
            return Err(GenError::invalid_field("retract plane sits inside the material", GenError::RETRACT_FIELD));
        }
        self.links.validate().map_err(|e| GenError::Invalid(e.into()))?;
        // #4704: the one helix law, for the entry too (it read only the
        // transition, so a Helix entry of radius 0 plunged). The fit is
        // the ladder's, per hole, against the room.
        if let Some(why) = helix_radius_refusal(self.entry, &self.links, self.helix_radius, None) {
            return Err(GenError::Invalid(why));
        }
        for h in &self.holes {
            if h.radius <= 0.0 {
                return Err(GenError::Invalid("hole radius must be positive".into()));
            }
            if h.floor_z >= h.top_z {
                return Err(GenError::Invalid(
                    "a bored hole must have its floor below its entry".into(),
                ));
            }
            // #261 part 2: a refusal about this hole points at its mouth.
            let mouth = Point3::new(h.xy.x, h.xy.y, h.top_z);
            if h.stepped {
                return Err(GenError::invalid_at(
                    format!(
                        "hole at ({}, {}) carries a counterbore fold - circular boring finishes \
                         the wall it can see and would silently miss the ring it cannot - run Detect holes on \
                         the Bore op: it lists a ring that opens at the mouth as its own hole and names one \
                         that does not (machine that one from the other side)",
                        h.xy.x, h.xy.y
                    ),
                    mouth,
                ));
            }
            // The mouth door: the rim's circle must stay inside the
            // wall - a cutter that cannot enter the hole mouth has no
            // ride to post (never let the rc <= 0 door below become a
            // silent empty path).
            let rc = h.radius - (self.tool_diameter * 0.5 + self.stock_to_leave);
            if rc <= 0.0 {
                return Err(GenError::invalid_at(
                    format!(
                        "a {} mm cutter has no circle left inside the {} mm hole at ({}, {})",
                        self.tool_diameter,
                        h.radius * 2.0,
                        h.xy.x,
                        h.xy.y
                    ),
                    mouth,
                ));
            }
            // #2830: a helix has its own floor and slope doors; the ring
            // plan's budget does not apply to it.
            if self.strategy != BoreStrategy::Rings {
                bore_helix::check(self, h, mouth)?;
                continue;
            }
            let through = h.through.then_some(self.through_allowance);
            if bore_ring_count(h.radius, self.tool_diameter, self.corner_radius, self.stock_to_leave, through).is_none() {
                return Err(GenError::invalid_at(
                    format!(
                        "the {:.3} mm hole at ({:.3}, {:.3}) cannot bore with a {:.3} mm cutter and {:.3} mm corner radius: \
                         the floor reach must be positive and resolvable, and the radial plan must fit within {MAX_BORE_RINGS} rings \
                         (maximum hole diameter {:.3} mm). Use a flat end mill, a larger tool, or a pocket operation",
                        h.radius * 2.0, tidy(h.xy.x), tidy(h.xy.y), self.tool_diameter,
                        self.corner_radius,
                        max_bore_diameter(self.tool_diameter, self.corner_radius, self.stock_to_leave, through),
                    ),
                    mouth,
                ));
            }
        }
        Ok(())
    }
}

/// A coordinate as a refusal prints it: noise under the printed
/// precision reads 0.000, never -0.000.
fn tidy(v: f64) -> f64 {
    if v.abs() < 5e-4 { 0.0 } else { v }
}

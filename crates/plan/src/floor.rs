//! Provenance: geometric floor section of the drill planner, in placed world mm.
//! A local opening is not permission to extend the tool below the part.
use camcraft_geometry::geometry::{Point3, is_unit_quat, transform_point};
use camcraft_kernel::floor_probe::ProbeBody;
use camcraft_motion::drilling::Hole;
use serde::Serialize;

const SKIN: f64 = 0.0001;
const SLICE: f64 = 0.02;

pub struct Floors(Result<ProbeBody, String>);

pub use camcraft_kernel::floor_probe::capture::{clear_probe, with_probe};
#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct Reading {
    pub floor: &'static str,
    pub reason: String,
}

impl Floors {
    pub fn placed(bytes: &[u8], pos: Point3, rot: [f64; 4]) -> Self {
        if !pos.is_finite() || !is_unit_quat(rot) {
            return Self(Err("invalid model placement".into()));
        }
        let mut rows = [[0.; 3]; 4];
        for (i, row) in rows[..3].iter_mut().enumerate() {
            row[i] = 1.;
            let [x, y, z] = *row;
            let q = transform_point(Point3::new(x, y, z), Point3::new(0., 0., 0.), rot);
            *row = [q.x, q.y, q.z];
        }
        rows[3] = [pos.x, pos.y, pos.z];
        Self(ProbeBody::placed(bytes, rows))
    }

    /// Imported area estimate and volume, only for a checked placement.
    pub fn area_volume(&self) -> Option<(f64, f64)> {
        self.0.as_ref().ok().map(ProbeBody::area_volume)
    }

    pub fn read(&mut self, h: &Hole) -> Reading {
        let result = self.section(h);
        match result {
            Ok(pair) => classify(pair, h.through),
            Err(reason) => Reading {
                floor: "cannot tell",
                reason,
            },
        }
    }

    fn section(&mut self, h: &Hole) -> Result<(bool, bool), String> {
        if ![h.xy.x, h.xy.y, h.radius, h.entry_z, h.floor_z]
            .iter()
            .all(|x| x.is_finite())
            || h.radius <= 0.001
            || h.entry_z <= h.floor_z + SLICE
        {
            return Err("invalid or undersized bore section".into());
        }
        self.0.as_mut().map_err(|e| e.clone())?.cylinder(
            [h.xy.x, h.xy.y, h.floor_z - SKIN - SLICE],
            h.radius - SKIN,
            SLICE,
        )
    }
}

fn classify(pair: (bool, bool), through: bool) -> Reading {
    let (floor, reason) = match pair {
        (false, true) if through => ("through", "through recognition and empty exit section"),
        (false, true) => ("opens below", "empty exit section"),
        (true, false) => ("really blind", "solid across the entire section"),
        (true, true) => ("opens partly", "both material and void in the section"),
        (false, false) => ("cannot tell", "inconsistent solid evidence"),
    };
    Reading {
        floor,
        reason: reason.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn both_booleans_needed() {
        for (pair, through, name) in [
            ((false, true), true, "through"),
            ((false, true), false, "opens below"),
            ((true, false), false, "really blind"),
            ((true, true), false, "opens partly"),
            ((false, false), true, "cannot tell"),
        ] {
            assert_eq!(classify(pair, through).floor, name);
        }
    }
}

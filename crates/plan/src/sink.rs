//! Provenance: axial section of a straight-sided countersink and CamCraft's
//! taper-tip law. This checks a tool request. It never creates a sharp point
//! by extending an unknown or truncated cone.
use crate::axial::Bore;
use serde::Deserialize;
use serde_json::{Value, json};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Demand {
    pub pilot: f64,
    pub mouth: f64,
    pub surface_z: f64,
    pub included_deg: f64,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Cone {
    pub diameter: f64,
    pub included_deg: f64,
    pub tip: Option<f64>,
    pub flute: Option<f64>,
    pub stickout: Option<f64>,
}

impl Demand {
    /// This is a size request even if recognition cannot resolve the pilot.
    /// Neither a drawing nor a tool envelope establishes the model's flank.
    pub fn check(&self, h: Option<&Bore>, tool: Option<&Cone>) -> Result<Value, String> {
        let Self {
            pilot,
            mouth,
            surface_z,
            included_deg,
        } = *self;
        if ![pilot, mouth, surface_z, included_deg]
            .into_iter()
            .all(f64::is_finite)
            || !(mouth > pilot && pilot > 0. && included_deg > 0. && included_deg < 180.)
        {
            return Err("need positive pilot, larger mouth, surface Z and included angle between 0 and 180 degrees".into());
        }
        let slope = 2. * (included_deg.to_radians() * 0.5).tan();
        let depth = (mouth - pilot) / slope;
        let apex = mouth / slope;
        if !depth.is_finite() || !apex.is_finite() || depth <= 0. {
            return Err("invalid cone depth".into());
        }
        let mut holds = Vec::new();
        match h {
            Some(b) if b.recognized && b.through && !b.stepped && b.floor=="through"
                && (b.radius*2.-pilot).abs()<=1e-5
                && (surface_z-b.entry_z-depth).abs()<=1e-5
                && surface_z-apex>b.floor_z => (),
            _=>holds.push("need a recognized through pilot with this diameter, junction height and tip clearance"),
        }
        let mut plunge = None;
        match tool {
            None => holds.push("missing cutter"),
            Some(t) => {
                if (t.included_deg - included_deg).abs() > 1e-9 || !t.included_deg.is_finite() {
                    holds.push("wrong or unknown included angle");
                }
                if !t.diameter.is_finite() || t.diameter < mouth {
                    holds.push("cutting diameter below mouth or unknown");
                }
                if let Some(tip) = t.tip.filter(|d| *d >= 0. && *d < pilot) {
                    let length = (mouth - tip) / slope;
                    if !t.flute.is_some_and(|v| v.is_finite() && v >= length) {
                        holds.push("missing or short cutting length");
                    }
                    if !t.stickout.is_some_and(|v| v.is_finite() && v > length) {
                        holds.push("missing or short projection");
                    }
                    if tip > 0. {
                        holds.push(
                            "flat tip not supported by native taper generation or verification",
                        );
                    }
                    if holds.is_empty() {
                        plunge = Some(length);
                    }
                } else {
                    holds.push("tip diameter missing or does not enter pilot");
                }
            }
        }
        Ok(
            json!({"seat_depth_mm":depth,"required":{"diameter_min_mm":mouth,
            "included_deg":included_deg,"tip_mm":0.0,"sharp_length_min_mm":apex,
            "projection_over_mm":apex},"axis_depth_mm":plunge,"holds":holds,
            "status":if holds.is_empty(){"check model flank and verify operation"}else{"held"}}),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn flank_entry_and_actual_tip_are_independent() {
        let need = Demand {
            pilot: 4.,
            mouth: 10.,
            surface_z: 12.,
            included_deg: 90.,
        };
        let mut cone = Cone {
            diameter: 11.,
            included_deg: 90.,
            tip: Some(0.),
            flute: Some(6.),
            stickout: Some(8.),
        };
        let mut hole = Bore {
            xy: [1., 2.],
            radius: 2.,
            entry_z: 9.,
            floor_z: 0.,
            through: true,
            stepped: false,
            recognized: true,
            floor: "through".into(),
            mouth: false,
        };
        let check = |h: &Bore, t: &Cone| {
            need.check(Some(h), Some(t)).expect("request")["axis_depth_mm"].as_f64()
        };
        assert!((check(&hole, &cone).unwrap() - 5.).abs() < 1e-8);
        cone.included_deg = 82.;
        assert_eq!(check(&hole, &cone), None);
        cone.included_deg = 90.;
        for tip in [None, Some(0.1), Some(4.)] {
            cone.tip = tip;
            assert_eq!(check(&hole, &cone), None);
        }
        cone.tip = Some(0.);
        hole.entry_z = 12.;
        assert_eq!(check(&hole, &cone), None);
        hole.entry_z = 9.;
        cone.stickout = None;
        assert_eq!(check(&hole, &cone), None);
        cone.stickout = Some(8.);
        cone.flute = Some(4.);
        assert_eq!(check(&hole, &cone), None);
    }
}

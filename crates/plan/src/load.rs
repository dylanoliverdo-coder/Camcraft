//! Cardinal loads from native planar pads or a declared rectangular blank.
//! Provenance: the shop's fixed-axis vise and paired parallel check.
//! All rectangles are guaranteed material, never face bounding boxes over holes.
use crate::{
    Side,
    holding::{Evidence, Grip, Vise},
};
use serde::{Deserialize, Serialize};
type Box3 = [[f64; 3]; 2];

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Body {
    pub source: String,
    pub bounds: Box3,
    /// Block only for declared solid stock. Existing pads must be supplied for a part.
    pub shape: Shape,
    /// Conservative removal envelope of each piece. Indexed exactly like Job.features.
    pub removals: Vec<Box3>,
}
#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Shape {
    Block,
    Part(Vec<Pad>),
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Pad {
    pub face: usize,
    pub bounds: Box3,
}
#[derive(Serialize)]
pub struct Load {
    pub side: Side,
    pub jaw_height: f64,
    pub above_grip: f64,
    pub review: Option<String>,
}
fn valid(b: Box3) -> bool {
    (0..3).all(|i| b[0][i].is_finite() && b[1][i].is_finite() && b[1][i] >= b[0][i])
}
fn covers(b: Box3, patch: Box3) -> bool {
    (0..3).all(|i| b[0][i] <= patch[0][i] && b[1][i] >= patch[1][i])
}
fn touches(a: Box3, b: Box3) -> bool {
    (0..3).all(|i| a[0][i] <= b[1][i] && a[1][i] >= b[0][i])
}
impl Body {
    fn pad(&self, normal: usize, sign: usize, rect: Box3) -> Option<usize> {
        match &self.shape {
            Shape::Block => Some(normal * 2 + sign + 1),
            Shape::Part(pads) => pads
                .iter()
                .find(|p| p.bounds[0][normal] == p.bounds[1][normal] && covers(p.bounds, rect))
                .map(|p| p.face),
        }
    }
    pub fn loads(&self, v: &Vise) -> Result<Vec<Load>, String> {
        v.validate()?;
        let b = self.bounds;
        if self.source.trim().is_empty()
            || !valid(b)
            || (0..3).any(|i| b[0][i] >= b[1][i])
            || self
                .removals
                .iter()
                .any(|r| !valid(*r) || (0..3).any(|i| r[0][i] == r[1][i]))
        {
            return Err("need body and work extents with source".into());
        }
        if let Shape::Part(pads) = &self.shape
            && pads.iter().any(|p| {
                !valid(p.bounds)
                    || !covers(b, p.bounds)
                    || p.face == 0
                    || (0..3).filter(|&i| p.bounds[0][i] == p.bounds[1][i]).count() != 1
            })
        {
            return Err("invalid flat patch".into());
        }
        let mut loads = vec![];
        for up in 0..3 {
            for bottom in 0..2 {
                for jaw in 0..3 {
                    if jaw == up {
                        continue;
                    }
                    let mut heights = v.parallels.heights.clone();
                    heights.sort_by(|x, y| y.total_cmp(x));
                    for bar in heights {
                        if let Some(load) = self.load(v, up, bottom, jaw, bar) {
                            loads.push(load);
                        }
                    }
                }
            }
        }
        Ok(loads)
    }
    fn load(&self, v: &Vise, up: usize, bottom: usize, jaw: usize, bar: f64) -> Option<Load> {
        let b = self.bounds;
        let along = 3 - up - jaw;
        let width = |i: usize| b[1][i] - b[0][i];
        let grip = v.height - bar;
        let opening = width(jaw);
        let pad_width = width(along).min(v.width).min(v.parallels.length);
        if opening > v.opening
            || opening <= 2. * v.parallels.thickness
            || grip < v.min_grip
            || grip < v.min_pad_height
            || grip >= width(up)
            || pad_width < v.min_pad_width
        {
            return None;
        }
        let center = (b[0][along] + b[1][along]) / 2.;
        let mut axis = [0.; 3];
        axis[up] = if bottom == 0 { 1. } else { -1. };
        let z = b[bottom][up];
        let edge = z + axis[up] * grip;
        let mut faces = [0; 2];
        let mut contacts = Vec::new();
        let mut obstacles = Vec::new();
        for (k, face) in faces.iter_mut().enumerate() {
            let inward = if k == 0 { 1. } else { -1. };
            let mut patch = b;
            patch[0][along] = center - pad_width / 2.;
            patch[1][along] = center + pad_width / 2.;
            patch[1 - bottom][up] = edge;
            patch[1 - k][jaw] = b[k][jaw];
            *face = self.pad(jaw, k, patch)?;
            contacts.push(patch);
            let mut obstacle = patch;
            obstacle[0][along] = center - v.width / 2.;
            obstacle[1][along] = center + v.width / 2.;
            obstacle[k][jaw] = if k == 0 { f64::MIN } else { f64::MAX };
            obstacle[bottom][up] = z - axis[up] * bar;
            obstacles.push(obstacle);
            let mut seat = patch;
            seat[1 - bottom][up] = z;
            seat[1 - k][jaw] += inward * v.parallels.thickness;
            self.pad(up, bottom, seat)?;
            contacts.push(seat);
            seat[bottom][up] = z - axis[up] * bar;
            seat[0][along] = center - v.parallels.length / 2.;
            seat[1][along] = center + v.parallels.length / 2.;
            obstacles.push(seat);
        }
        let indices = |boxes: &[Box3]| {
            self.removals
                .iter()
                .enumerate()
                .filter_map(|(i, &r)| boxes.iter().any(|&a| touches(r, a)).then_some(i))
                .collect()
        };
        let facts = Grip {
            source: self.source.clone(),
            faces,
            jaw_axis: jaw,
            opening,
            pad_width,
            stock_height: width(up),
            parallel: bar,
            supported: [true, true],
        };
        let review = facts.issue(v);
        let side = Side {
            axis,
            label: format!(
                "{} up {:?}, clamp axis {jaw}, parallel {bar} mm",
                v.name, axis
            ),
            uses: 0,
            grip: Some(Evidence::Facts(facts)),
            jaws: indices(&obstacles),
            loses_grip_after: indices(&contacts),
            needs: vec![],
            setup_minutes: None,
        };
        Some(Load {
            side,
            jaw_height: grip,
            above_grip: width(up) - grip,
            review,
        })
    }
}

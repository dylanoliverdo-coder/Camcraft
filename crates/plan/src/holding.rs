//! Geometric loads only. Provenance: the fixed-axis workholding contract.
//! A seated load does not certify clamp force or deflection under cutting loads.
use serde::{Deserialize, Serialize};

#[derive(Deserialize, Serialize)]
#[serde(untagged)]
pub enum Evidence<T> {
    Facts(T),
    Label(String),
    Incomplete(serde_json::Value),
}
impl<T> From<&str> for Evidence<T> {
    fn from(s: &str) -> Self {
        Self::Label(s.into())
    }
}
impl<T> Evidence<T> {
    pub fn facts(&self) -> Option<&T> {
        if let Self::Facts(t) = self {
            Some(t)
        } else {
            None
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Holder {
    pub source: String,
    /// Ordered [height, lower diameter, upper diameter] from the gauge end.
    pub sections: Vec<[f64; 3]>,
}
fn positive(x: f64) -> bool {
    x.is_finite() && x > 0.
}
impl Holder {
    pub fn valid(&self) -> bool {
        !self.source.trim().is_empty()
            && !self.sections.is_empty()
            && self.sections.iter().flatten().copied().all(positive)
    }
}
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Grip {
    pub source: String,
    pub faces: [usize; 2],
    pub jaw_axis: usize,
    pub opening: f64,
    pub pad_width: f64,
    pub stock_height: f64,
    pub parallel: f64,
    pub supported: [bool; 2],
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Vise {
    pub name: String,
    pub source: String,
    pub width: f64,
    pub height: f64,
    pub opening: f64,
    pub min_pad_width: f64,
    pub min_pad_height: f64,
    pub min_grip: f64,
    pub aspect_review: f64,
    pub parallels: Bars,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Bars {
    pub length: f64,
    pub thickness: f64,
    pub heights: Vec<f64>,
    pub confirmed: bool,
}
impl Vise {
    pub fn validate(&self) -> Result<(), String> {
        if self.name.trim().is_empty()
            || self.source.trim().is_empty()
            || ![
                self.width,
                self.height,
                self.opening,
                self.min_pad_height,
                self.min_pad_width,
                self.min_grip,
                self.aspect_review,
                self.parallels.length,
                self.parallels.thickness,
            ]
            .into_iter()
            .all(positive)
            || self.parallels.heights.is_empty()
            || !self.parallels.heights.iter().copied().all(positive)
        {
            return Err("bad vise dimensions or source".into());
        }
        Ok(())
    }
}
impl Grip {
    /// Compare declared measurements even if some other grip facts are absent.
    pub(crate) fn conflict(&self, v: &Vise) -> Option<String> {
        if self.source.trim().is_empty() {
            return None;
        }
        if positive(self.opening) && self.opening > v.opening {
            return Some(format!("opening {} exceeds {} mm", self.opening, v.opening));
        }
        if positive(self.pad_width)
            && (self.pad_width > v.width || self.pad_width < v.min_pad_width)
        {
            return Some(format!(
                "pad {} outside {}..{} mm",
                self.pad_width, v.min_pad_width, v.width
            ));
        }
        None
    }

    pub fn issue(&self, v: &Vise) -> Option<String> {
        let h = v.height - self.parallel;
        if self.source.trim().is_empty()
            || self.faces[0] == self.faces[1]
            || self.jaw_axis >= 3
            || ![
                self.opening,
                self.pad_width,
                self.stock_height,
                self.parallel,
            ]
            .into_iter()
            .all(positive)
        {
            return Some("missing grip geometry".into());
        }
        if self.opening > v.opening
            || self.opening <= 2. * v.parallels.thickness
            || h < v.min_grip
            || h < v.min_pad_height
            || h >= self.stock_height
            || self.pad_width < v.min_pad_width
            || self.pad_width > v.width
            || self.pad_width > v.parallels.length
        {
            return Some(format!(
                "unsupported load opening {} grip {h} pad {}",
                self.opening, self.pad_width
            ));
        }
        if !self.supported.into_iter().all(|x| x) {
            return Some("missing stock above one or both parallels".into());
        }
        let ratio = (self.stock_height - h) / h;
        if ratio >= v.aspect_review {
            return Some(format!(
                "height over grip {ratio} at or above {} needs review",
                v.aspect_review
            ));
        }
        if !v.parallels.confirmed || !v.parallels.heights.contains(&self.parallel) {
            return Some("unverified parallel set or height".into());
        }
        None
    }
}

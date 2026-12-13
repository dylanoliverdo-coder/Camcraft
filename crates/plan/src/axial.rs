//! Provenance: CamCraft's counterbore mouth detector, internal thread tables
//! and Thread helix geometry. Advice only. Generation and verification remain mandatory.
use camcraft_tools::{
    thread_form::ThreadForm,
    thread_mill,
    thread_table::{STD_METRIC, STD_UN, StdName},
    tools::{Tool, ToolKind},
};
use serde::Deserialize;
use serde_json::{Value, json};

/// Numerical identity in native world mm, never a machining allowance.
const EPS: f64 = 1e-5;

#[derive(Deserialize, Debug, Clone)]
pub struct Bore {
    pub xy: [f64; 2],
    pub radius: f64,
    pub entry_z: f64,
    pub floor_z: f64,
    pub through: bool,
    pub stepped: bool,
    pub recognized: bool,
    pub floor: String,
    pub mouth: bool,
}

pub fn pilot(d: f64, limits: [f64; 2]) -> Result<(), String> {
    if !d.is_finite() || d <= 0. || !crate::fit::finite_range(limits) {
        return Err("need pilot diameter and finished limits".into());
    }
    if d >= limits[0] {
        return Err(format!(
            "pilot {d} leaves no finishing stock at minimum {} mm",
            limits[0]
        ));
    }
    Ok(())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Seat {
    pub xy: [f64; 2],
    pub diameter: f64,
    pub entry_z: f64,
    pub depth: f64,
}
impl Seat {
    pub fn check(&self, holes: &[Bore]) -> Result<(), String> {
        let matched = holes
            .iter()
            .filter(|h| {
                h.recognized
                    && h.mouth
                    && h.stepped
                    && !h.through
                    && h.floor == "opens partly"
                    && self.depth > 0.
                    && self.diameter > 0.
                    && [
                        self.xy[0] - h.xy[0],
                        self.xy[1] - h.xy[1],
                        self.entry_z - h.entry_z,
                        self.depth - (h.entry_z - h.floor_z),
                        self.diameter - 2. * h.radius,
                    ]
                    .iter()
                    .all(|d| d.abs() <= EPS)
            })
            .count();
        if matched != 1 {
            return Err(
                "no unique wide seat opening on this side at requested size and depth".into(),
            );
        }
        Ok(())
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Thread {
    pub callout: String,
    pub thread_depth: f64,
    pub drill_depth: f64,
    pub pilot_limits: [f64; 2],
    pub infeed: Option<f64>,
    pub tap_lead: Option<f64>,
    pub climb: Option<bool>,
}

fn standard(s: &str) -> Result<StdName, String> {
    let (name, class) = s
        .trim()
        .rsplit_once('-')
        .ok_or("need thread callout with class")?;
    let row = match class {
        "6H" => STD_METRIC
            .iter()
            .find(|r| {
                r.name == name || name.strip_suffix(".0") == Some(r.name) && !r.name.contains('.')
            })
            .map(StdName::Metric),
        "2B" => STD_UN
            .iter()
            .find(|r| r.name == name || r.name.strip_prefix("No.") == Some(name))
            .map(StdName::Un),
        _ => None,
    };
    row.ok_or_else(|| format!("unsupported print callout or class {s}"))
}
impl Thread {
    /// Use the **basic** minor radius for the helix centre, independently
    /// of measured drill diameter. Using the latter moves the major circle.
    pub fn recipe(&self, holes: &[&Bore], drill: &Tool, mill: &Tool) -> Result<Value, String> {
        let row = standard(&self.callout)?;
        let pitch = row.pitch_mm();
        let (lo, hi) = row.band()?;
        let [min, max] = self.pilot_limits;
        let d = drill.diameter;
        if !crate::fit::finite_range([min, max]) || !(lo.max(min) <= d && d <= hi.min(max)) {
            return Err(format!(
                "pilot {d} must fit both print {min}..{max} and class minor {lo}..{hi} mm"
            ));
        }
        let depth = self.thread_depth;
        let extra = self.drill_depth - depth;
        if !(depth > 0. && extra > 0. && self.drill_depth.is_finite()) || holes.is_empty() {
            return Err("need blind targets and positive pilot relief below thread".into());
        }
        if drill.kind != ToolKind::Drill
            || !drill.is_sane()
            || drill.tip_angle != 180.
            || drill.flute_len < self.drill_depth
        {
            return Err(format!(
                "need flat-bottom drill {d} with {} mm flute or more for full diameter at the model floor",
                self.drill_depth
            ));
        }
        let lead = pitch / 4.;
        let h = ThreadForm::Iso60.depth(pitch, false);
        let basic = row.major_mm() * 0.5 - h;
        let request = format!(
            "need 60 degree thread mill, pitch {pitch}, diameter > {} and < {}, axial reach >= {} mm",
            2. * h,
            d.min(2. * basic),
            depth + lead
        );
        if mill.kind == ToolKind::Tap {
            let why = match self.tap_lead {
                Some(l) if l > extra => "tap lead exceeds relief",
                Some(l) if l > 0. => "tap needs a separate synchronized cycle",
                _ => "tap lead unknown",
            };
            return Err(format!("{why} ({extra} mm below thread); {request}"));
        }
        if !thread_mill::is_thread_mill(mill.kind)
            || !mill.is_sane()
            || mill.thread_form != ThreadForm::Iso60
            || thread_mill::resolve_pitch(mill, Some(pitch)).is_err()
            || mill.diameter >= d.min(2. * basic)
            || mill.diameter <= 2. * h
            || lead > extra
            || mill.flute_len + mill.shank_len < depth + lead
            || (mill.flute_len < depth + lead && mill.shank_d + 2. * h > mill.diameter)
        {
            return Err(request);
        }
        let infeed = self.infeed.unwrap_or(h);
        if !(infeed > 0. && infeed <= h) {
            return Err(format!("radial step must be positive and at most {h} mm"));
        }
        let mut pilots = Vec::new();
        let mut threads = Vec::new();
        for b in holes {
            if ![b.entry_z, b.floor_z, b.radius, b.xy[0], b.xy[1]]
                .iter()
                .all(|v| v.is_finite())
                || !b.recognized
                || b.through
                || b.stepped
                || b.floor != "really blind"
                || (2. * b.radius - d).abs() > EPS
                || (b.entry_z - b.floor_z - self.drill_depth).abs() > EPS
            {
                return Err(format!(
                    "{} at {:?} needs a matching solid blind pilot {d} x {} mm",
                    self.callout, b.xy, self.drill_depth
                ));
            }
            let at = |radius: f64, floor: f64| json!({"xy":b.xy,"entry_z":b.entry_z,"floor_z":floor,"radius":radius,"through":false,"stepped":false});
            pilots.push(at(b.radius, b.floor_z));
            threads.push(at(basic, b.entry_z - depth - lead));
        }
        Ok(
            json!({"choice":1,"strategy":"thread_mill","callout":self.callout,"major_mm":row.major_mm(),"pitch_mm":pitch,
 "class_minor_mm":[lo,hi],"relief_mm":extra,"lead_in_mm":lead,
 "controls":{"climb":{"default":true,"choices":[true,false],"reason":"climb for the standard right hand helix, reverse travel for conventional"},"infeed":{"default":h,"max":h,"min_exclusive":0,"reason":"radial depth of the thread form"},"order":["pilot","thread"],"cutter_limit":request},
 "pilot":{"holes":pilots},"finish":{"holes":threads,"pitch":pitch,"hand":"right","climb":self.climb.unwrap_or(true),"infeed":infeed}}),
        )
    }
}

#[cfg(test)]
mod tests;

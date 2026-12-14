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

/// Planning screen on diametral stock, not a reamer maker limit.
/// Source: shared hole policy v1, upper quartile of reaming stock.
pub const REAM_STOCK_MM: f64 = 0.30;

pub fn pilot(d: f64, limits: [f64; 2]) -> Result<(), String> {
    check_pilot(d, limits, Some(REAM_STOCK_MM))
}

pub fn check_pilot(d: f64, limits: [f64; 2], ream_max: Option<f64>) -> Result<(), String> {
    if !d.is_finite() || d <= 0. {
        return Err("need positive pilot diameter".into());
    }
    if !crate::fit::finite_range(limits) {
        return Err("need positive ordered finish limits".into());
    }
    if d >= limits[0] {
        return Err(format!(
            "pilot {d} leaves no finishing stock at minimum {} mm",
            limits[0]
        ));
    }
    if let Some(max) = ream_max {
        if !max.is_finite() || max <= 0. {
            return Err("need positive maximum reaming stock".into());
        }
        if d < limits[1] - max {
            return Err(format!(
                "diametral stock {} mm at maximum finish exceeds reamer limit {max} mm",
                limits[1] - d
            ));
        }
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
        if !self.depth.is_finite() || self.depth <= 0. {
            return Err("need positive seat depth".into());
        }
        if !self.diameter.is_finite() || self.diameter <= 0. {
            return Err("need positive seat diameter".into());
        }
        let mut rows: Vec<_> = holes
            .iter()
            .filter(|h| (self.xy[0] - h.xy[0]).abs() <= EPS && (self.xy[1] - h.xy[1]).abs() <= EPS)
            .collect();
        if rows.is_empty() {
            return Err(format!("no bore at {:?}", self.xy));
        }
        let mut keep = |test: &dyn Fn(&Bore) -> bool, reason: &str| -> Result<(), String> {
            rows.retain(|h| test(h));
            if rows.is_empty() {
                return Err(reason.to_owned());
            }
            Ok(())
        };
        keep(&|h| h.recognized, "bore not recognized")?;
        keep(&|h| h.mouth, "no wide mouth on this side")?;
        keep(&|h| h.stepped, "no shoulder")?;
        keep(&|h| !h.through, "wide cylinder goes through")?;
        keep(
            &|h| h.floor == "opens partly",
            "partial opening at shoulder not established",
        )?;
        keep(
            &|h| (h.entry_z - self.entry_z).abs() <= EPS,
            "entry height differs",
        )?;
        keep(
            &|h| (h.radius * 2. - self.diameter).abs() <= EPS,
            "seat diameter differs",
        )?;
        keep(
            &|h| (h.entry_z - h.floor_z - self.depth).abs() <= EPS,
            "seat depth differs",
        )?;
        if rows.len() != 1 {
            return Err(format!("{} coincident seats", rows.len()));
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
    /// Axial space below the full diameter, measured to the first obstruction.
    pub point_space_mm: Option<f64>,
    pub infeed: Option<f64>,
    pub tap_lead: Option<f64>,
    pub climb: Option<bool>,
}

fn split_hand(text: &str) -> (&str, &str) {
    let s = text.trim();
    for (suffix, hand) in [
        ("-LH", "left"),
        (" LH", "left"),
        ("-RH", "right"),
        (" RH", "right"),
    ] {
        if s.to_ascii_uppercase().ends_with(suffix) {
            return (s[..s.len() - suffix.len()].trim_end(), hand);
        }
    }
    (s, "right")
}

fn standard(s: &str) -> Result<StdName, String> {
    let (name, class) = split_hand(s)
        .0
        .rsplit_once('-')
        .ok_or("need thread callout with class")?;
    if class == "6h" {
        return Err("6h denotes an external thread, need internal class 6H".into());
    }
    let n = name.trim().to_ascii_uppercase().replace('×', "X");
    let row = match class.to_ascii_uppercase().as_str() {
        "6H" => STD_METRIC
            .iter()
            .find(|r| {
                let label = r.name.to_ascii_uppercase();
                // Native metric table is coarse-first. Match the entire nominal,
                // never a prefix or a missing fine pitch.
                if !n.contains('X') {
                    return label.split_once('X').is_some_and(|(d, _)| d == n);
                }
                n == label || (n.strip_suffix(".0") == Some(&*label) && !label.contains('.'))
            })
            .map(StdName::Metric),
        "2B" => STD_UN
            .iter()
            .find(|r| {
                let label = r.name.to_ascii_uppercase();
                n == label || label.strip_prefix("NO.") == Some(n.strip_prefix('#').unwrap_or(&n))
            })
            .map(StdName::Un),
        _ => return Err(format!("unsupported internal thread class {class}")),
    };
    row.ok_or_else(|| format!("no {class} row for {name}"))
}
impl Thread {
    /// Use the larger of the actual pilot and basic minor for the helix
    /// reference. Subtract only the excess over basic from the form depth
    /// to reach the specified major. The drill keeps its measured size.
    pub fn recipe(&self, holes: &[&Bore], drill: &Tool, mill: &Tool) -> Result<Value, String> {
        let row = standard(&self.callout)?;
        let pitch = row.pitch_mm();
        let (lo, hi) = row.band()?;
        let [min, max] = self.pilot_limits;
        // A centre-cutting end mill selects a native Bore, never a drill
        // with the mill diameter. A single circuit must sweep the centre.
        let boring = drill.kind == ToolKind::EndMill;
        let d = if boring {
            2. * holes.first().ok_or("no blind targets")?.radius
        } else {
            drill.diameter
        };
        if !crate::fit::finite_range([min, max]) || !(lo.max(min) <= d && d <= hi.min(max)) {
            return Err(format!(
                "pilot {d} must fit both print {min}..{max} and class minor {lo}..{hi} mm"
            ));
        }
        let depth = self.thread_depth;
        let extra = self.drill_depth - depth;
        if holes.is_empty() {
            return Err("no blind targets".into());
        }
        if !depth.is_finite() || depth <= 0. {
            return Err("need positive thread depth".into());
        }
        if !(extra > 0. && self.drill_depth.is_finite()) {
            return Err("need positive pilot relief below thread".into());
        }
        if boring {
            if !drill.center_cutting || drill.corner_r != 0. {
                return Err("pilot boring needs a square, centre-cutting end mill".into());
            }
            if drill.diameter <= d / 2. || drill.diameter >= d {
                return Err(format!(
                    "pilot mill diameter must exceed {} and be below {d} mm to sweep centre",
                    d / 2.
                ));
            }
        } else if drill.kind != ToolKind::Drill {
            return Err("pilot needs a drill or a centre-cutting end mill".into());
        }
        let point = camcraft_motion::drilling::drill_point_length(drill)
            .map_err(|e| format!("pilot point: {e:?}"))?;
        let reach = self.drill_depth + point;
        if drill.flute_len < reach {
            return Err(format!(
                "pilot flute {} mm shorter than {reach} mm including its point",
                drill.flute_len
            ));
        }
        if !drill.is_sane() {
            return Err("invalid pilot tool record".into());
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
        let reject = |fact: &str| Err(format!("{fact}; {request}"));
        if !thread_mill::is_thread_mill(mill.kind) {
            return reject("tool is not a thread mill");
        }
        if mill.thread_form != ThreadForm::Iso60 {
            return reject("thread form differs");
        }
        if let Err(why) = thread_mill::resolve_pitch(mill, Some(pitch)) {
            return reject(&why);
        }
        if mill.diameter >= d.min(2. * basic) {
            return reject("mill too wide for minor circle");
        }
        if mill.diameter <= 2. * h {
            return reject("mill too narrow for form depth");
        }
        if lead > extra {
            return reject("quarter-pitch lead exceeds bottom relief");
        }
        let reach = mill.flute_len + mill.shank_len;
        if reach < depth + lead {
            return reject(&format!("reach is {reach} mm"));
        }
        if mill.flute_len < depth + lead && mill.shank_d + 2. * h > mill.diameter {
            return reject("shank enters pilot wall");
        }
        if !mill.is_sane() {
            return reject("invalid mill record");
        }
        // A class minimum rounded below the basic minor needs the same
        // finishing circle. Keep the actual drill for the pilot and fit checks.
        let thread_radius = (d * 0.5).max(basic);
        let allowance = thread_radius - basic;
        let hand = split_hand(&self.callout).1;
        let infeed = self.infeed.unwrap_or(h);
        if !(infeed > 0. && infeed <= h) {
            return Err(format!("radial step must be positive and at most {h} mm"));
        }
        let passes = camcraft_motion::machining2d::ThreadPasses {
            allowance,
            ..Default::default()
        };
        if let Some(reason) = passes.refusal(Some(h), infeed) {
            return Err(reason);
        }
        let mut pilots = Vec::new();
        let mut threads = Vec::new();
        for b in holes {
            let fact = if ![b.entry_z, b.floor_z, b.radius, b.xy[0], b.xy[1]]
                .iter()
                .all(|v| v.is_finite())
            {
                Some("non-finite bore geometry")
            } else if !b.recognized {
                Some("unrecognized pilot")
            } else if b.through {
                Some("through hole")
            } else if b.stepped {
                Some("stepped cylinder")
            } else if b.floor != "really blind" {
                Some("floor not closed")
            } else if boring && !(lo.max(min)..=hi.min(max)).contains(&(2. * b.radius)) {
                Some("bored pilot outside print or class limits")
            } else if boring && !(b.radius < drill.diameter && drill.diameter < 2. * b.radius) {
                Some("pilot mill must fit and sweep the centre of every bore")
            } else if (2. * b.radius - d).abs() > EPS {
                Some("pilot diameter mismatch")
            } else if (b.entry_z - b.floor_z - self.drill_depth).abs() > EPS {
                Some("pilot depth mismatch")
            } else {
                None
            };
            if let Some(why) = fact {
                return Err(format!("{} at {:?}: {why}", self.callout, b.xy));
            }
            let at = |radius: f64, floor: f64| json!({"xy":b.xy,"entry_z":b.entry_z,"floor_z":floor,"radius":radius,"through":false,"stepped":false});
            if point > 0.
                && !self
                    .point_space_mm
                    .is_some_and(|z| z.is_finite() && z > point)
            {
                return Err(
                    "pilot point may pierce the part; confirm free depth under every pilot".into(),
                );
            }
            pilots.push(at(b.radius, b.floor_z - point));
            threads.push(at(thread_radius, b.entry_z - depth - lead));
        }
        Ok(
            json!({"choice":1,"strategy":"thread_mill","callout":self.callout,"major_mm":row.major_mm(),"pitch_mm":pitch,
 "warning":"not checked: pitch diameter, flank, wear, spring; gauge the first one",
 "class_minor_mm":[lo,hi],"relief_mm":extra,"lead_in_mm":lead,
 "controls":{"climb":{"default":true,"choices":[true,false],"reason":"climb follows the stated hand, reverse travel for conventional"},"infeed":{"default":h,"max":h,"min_exclusive":0,"reason":"radial depth of the thread form"},"order":["pilot","thread"],"cutter_limit":request},
 "point_mm":point,"pilot_kind":if boring { "bore" } else { "drill" },
 "pilot":{"holes":pilots},"finish":{"holes":threads,"pitch":pitch,"hand":hand,"depth_allowance":allowance,"climb":self.climb.unwrap_or(true),"infeed":infeed}}),
        )
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod independent;

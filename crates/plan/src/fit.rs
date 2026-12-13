//! Evidence checks for the three stages. Provenance: process planning step one.
use crate::{Assembly, Feature, Graph, Job, Pick, Policy, State, table::Block};
use serde::Deserialize;
#[derive(Deserialize)]
pub struct HoleRules {
    pub schema: String,
    pub source: String,
    pub priority: Vec<String>,
    pub nominal_is_limit: bool,
    pub tool_rounding_units: f64,
    pub no_print_note: String,
    pub axis_line_epsilon_in: f64,
    pub axis_line_epsilon_mm: f64,
}
impl HoleRules {
    pub fn validate(&self) -> Result<(), String> {
        if self.schema != "hole-rules/1"
            || self.nominal_is_limit
            || self.source.is_empty()
            || self.no_print_note.is_empty()
            || self.priority != ["explicit_limits", "general_tolerance", "unknown"]
            || self.tool_rounding_units != 0.5
            || !self.axis_line_epsilon_mm.is_finite()
            || !self.axis_line_epsilon_in.is_finite()
            || (self.axis_line_epsilon_in * 25.4 - self.axis_line_epsilon_mm).abs()
                > 4. * f64::EPSILON * self.axis_line_epsilon_mm
            || self.axis_line_epsilon_mm <= 0.
        {
            return Err("missing or incompatible shared hole rules".into());
        }
        Ok(())
    }
}

pub fn finite_range(bounds: [f64; 2]) -> bool {
    let [a, b] = bounds;
    a.is_finite() && b.is_finite() && a > 0. && b >= a
}

impl Feature {
    pub fn band(&self) -> Option<[f64; 2]> {
        self.limits_mm.or_else(|| {
            self.nominal_mm
                .zip(self.general_mm)
                .map(|(d, t)| [d - t, d + t])
        })
    }
}
impl Policy {
    pub(crate) fn fit(
        &self,
        j: &Job,
        i: usize,
        t: &Assembly,
        clearance: Option<f64>,
    ) -> Option<Block> {
        let f = &j.features[i];
        let d = t.diameter_mm;
        let disc = t.family == "Keyseat";
        let mut missing = Vec::new();
        let lengths = if disc {
            vec![
                ("neck reach", t.neck_mm),
                ("shoulder reach", t.shoulder_mm),
                ("stickout", t.stickout_mm),
            ]
        } else {
            vec![("flute", t.flute_mm), ("stickout", t.stickout_mm)]
        };
        if f.depth_mm.is_none() {
            missing.push("depth")
        }
        for (label, length) in lengths {
            if let Some(reason) = self.check("reach", f.depth_mm, length) {
                return Some(reason);
            }
            if length.is_none() {
                missing.push(label)
            }
        }
        if disc {
            if let Some(b) = self
                .check("width", t.thickness_mm, f.slot_height_mm)
                .or_else(|| self.check("width", t.neck_diameter_mm, f.neck_space_mm))
            {
                return Some(b);
            }
            if t.thickness_mm.is_none() || f.slot_height_mm.is_none() {
                missing.push("disc thickness or slot height")
            }
            if t.neck_diameter_mm.is_none() || f.neck_space_mm.is_none() {
                missing.push("neck or neck clearance")
            }
        }
        if let Some(reason) = self
            .check("corner", Some(d / 2.), f.corner_mm)
            .or_else(|| self.check("width", Some(d), f.max_diameter_mm))
            .or_else(|| self.check("collision", clearance, Some(0.)))
        {
            return Some(reason);
        }
        if self.corner_roles.contains(&f.kind) && f.corner_mm.is_none() && !f.no_inside_corner {
            missing.push("inside corner")
        }
        if f.max_diameter_mm.is_none() && !self.holes.contains(&f.kind) {
            missing.push("width")
        }
        if self.holes.contains(&f.kind) {
            let mut required = vec![f.band()];
            if self.pilot_kinds.contains(&f.kind) {
                for next in &j.features {
                    if self.pilots.contains(&next.kind) && next.needs.contains(&i) {
                        if matches!(next.kind.as_str(), "ream" | "bore") {
                            if let Some(limits) = next.band() {
                                if let Err(why) = crate::axial::check_pilot(
                                    d,
                                    limits,
                                    (next.kind == "ream").then_some(crate::axial::REAM_STOCK_MM),
                                ) {
                                    return Some(Block("size", why));
                                }
                            } else {
                                missing.push("finished minimum diameter")
                            }
                        }
                        required.push(next.pilot_mm)
                    }
                }
            }
            if self.shared.is_none() {
                missing.push("shared hole limits policy")
            }
            let round = t
                .unit_mm
                .zip(self.shared.as_ref())
                .map(|(u, r)| u * r.tool_rounding_units);
            if round.is_none() {
                missing.push("tool precision")
            }
            for band in required {
                if let Some([lo, hi]) = band {
                    if let Some(r) = round {
                        if d + r < lo || d - r > hi {
                            return Some(Block("size", format!("{d} ± {r} outside {lo}..{hi} mm")));
                        }
                        if d < lo || d > hi {
                            missing.push("rounded tool straddles size limit")
                        }
                    }
                } else {
                    missing.push("print or general limits")
                }
            }
        }
        if !t
            .holder
            .as_ref()
            .and_then(|h| h.facts())
            .is_some_and(|h| h.valid())
        {
            missing.push("holder")
        }
        if clearance.is_none() {
            missing.push("holder clearance")
        }
        if t.available != Some(true) && t.buyable != Some(true) {
            missing.push("availability")
        }
        missing.sort_unstable();
        missing.dedup();
        if missing.is_empty() {
            None
        } else {
            Some(Block("unknown", missing.join(", ")))
        }
    }
}
impl Graph {
    pub(crate) fn pilot(&self, s: State, i: usize) -> Option<Block> {
        let f = &self.job.features[i];
        let mut issue = "no completed pilot";
        let mut unknown = None;
        for &a in &f.needs {
            let p = &self.job.features[a];
            if !s.cut(a) || !self.policy.pilot_kinds.contains(&p.kind) {
                continue;
            }
            // The primary axis is only the first possible opening. With
            // multiple openings the entry still needs checking below.
            if s.side
                .is_none_or(|side| !self.tables[side][a].aligned || !self.tables[side][i].aligned)
            {
                issue = "pilot on wrong side";
                continue;
            }
            let (Some(x), Some(y), Some(spec)) =
                (f.center_mm, p.center_mm, self.policy.shared.as_ref())
            else {
                unknown = Some("pilot axis line or shared policy");
                continue;
            };
            let mut cross = [0.; 3];
            for (k, u) in cross.iter_mut().enumerate() {
                let b = (k + 1) % 3;
                let c = (k + 2) % 3;
                *u = (x[b] - y[b]) * f.axis[c] - (x[c] - y[c]) * f.axis[b];
            }
            let norm = |v: [f64; 3]| v[0].hypot(v[1]).hypot(v[2]);
            let gap = norm(cross) / norm(f.axis);
            if !gap.is_finite() || gap > spec.axis_line_epsilon_mm {
                return Some(Block(
                    "pilot",
                    format!(
                        "pilot axis gap {gap} mm exceeds {}",
                        spec.axis_line_epsilon_mm
                    ),
                ));
            }
            let (Some([lo, hi]), Some([a, b])) = (f.pilot_mm, p.band()) else {
                unknown = Some("pilot size or required interval");
                continue;
            };
            if a < lo || b > hi {
                return Some(Block(
                    "pilot",
                    format!("pilot size {a}..{b} outside {lo}..{hi} mm"),
                ));
            }
            if !p.other_axes.is_empty() {
                unknown = Some("pilot entry side");
                continue;
            }
            return None;
        }
        Some(unknown.map_or_else(
            || Block("pilot", format!("{issue} for piece {i}")),
            |x| Block("unknown", x.into()),
        ))
    }
    pub(crate) fn frequency(&self, s: State, p: Pick) -> u64 {
        match p {
            Pick::Side(i) => self.job.sides[i].uses,
            Pick::Feature(i) => self.job.features[i].uses,
            Pick::Tool(t) => s
                .pending
                .and_then(|i| {
                    let f = &self.job.features[i];
                    f.programs_by_tool
                        .as_ref()
                        .map(|counts| &counts[t])
                        .or_else(|| self.job.tools[t].uses.get(&f.kind))
                })
                .copied()
                .unwrap_or_default(),
        }
    }
}

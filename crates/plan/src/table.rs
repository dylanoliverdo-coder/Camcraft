//! Provenance: fixed-axis feature facts and CamCraft's rotating tool taxonomy.
//! Only this layer touches dimensions. Indices in a job are zero based.
use crate::{Job, Policy};
use camcraft_geometry::geometry::Point3;
use camcraft_tools::tools::ToolKind;
use std::collections::BTreeMap;

#[derive(Clone, Debug)]
pub(crate) struct Block(pub &'static str, pub String);
pub(crate) struct Cell {
    pub block: Option<Block>,
    pub quote: Option<usize>,
}
pub(crate) struct Site {
    pub aligned: bool,
    pub cells: Vec<Cell>,
}
pub(crate) type Tables = Vec<Vec<Site>>;

fn axis([x, y, z]: [f64; 3]) -> Result<Point3, String> {
    let v = Point3::new(x, y, z);
    let n = v.dot(v).sqrt();
    if (n - 1.).abs() <= 0.001 {
        Ok(Point3::new(x / n, y / n, z / n))
    } else {
        Err("expected a unit work direction".into())
    }
}

pub(crate) fn aligned(a: [f64; 3], b: [f64; 3]) -> bool {
    matches!((axis(a),axis(b)),(Ok(x),Ok(y)) if x.dot(y)>1.-1e-10)
}
fn kind(name: &str) -> Option<(ToolKind, bool)> {
    use ToolKind::*;
    Some((
        match name {
            "EndMill" => EndMill,
            "BullNose" => BullNose,
            "BallNose" => BallNose,
            "Taper" => Taper,
            "Drill" => Drill,
            "Tap" => Tap,
            "Reamer" => Reamer,
            "Keyseat" => Keyseat,
            "Bore" => Bore,
            // Face and spot are distinct process roles within the native kinds.
            "Spot" => Drill,
            "FaceMill" => EndMill,
            _ => return None,
        },
        matches!(name, "FaceMill" | "Spot"),
    ))
}

impl Policy {
    // Numeric fails are comparisons of a demand against a capacity plus the row's margin.
    pub(crate) fn check(
        &self,
        k: &'static str,
        x: Option<f64>,
        base: Option<f64>,
    ) -> Option<Block> {
        let (a, b) = x.zip(base)?;
        let limit = self.rules[k].limit.as_ref()?;
        let bound = b + limit.margin_mm;
        let op = match limit.comparison {
            crate::Comparison::Above if a > bound => ">",
            crate::Comparison::Touch if a <= bound => "<=",
            crate::Comparison::Below if a < bound => "<",
            _ => return None,
        };
        Some(Block(k, format!("{a} {op} {bound} mm")))
    }
}

impl Job {
    pub(crate) fn validate(&self, p: &Policy) -> Result<(), String> {
        let n = self.features.len();
        p.vise.validate()?;
        if let Some(r) = &p.shared {
            r.validate()?
        }
        if p.rules
            .values()
            .filter_map(|r| r.limit.as_ref())
            .any(|l| !l.margin_mm.is_finite())
        {
            return Err("nonfinite margin".into());
        }
        if !(1..=1024).contains(&n)
            || self.sides.is_empty()
            || self.sides.len() > 256
            || n.saturating_mul(self.sides.len())
                .saturating_mul(self.tools.len())
                > 8_000_000
            || !(1..=4096).contains(&self.tools.len())
            || !(1..=16).contains(&p.max_setups)
            || !(1..=1_000_000).contains(&p.max_states)
            || self.source.trim().is_empty()
            || p.cost_source.trim().is_empty()
        {
            return Err("need sources, 1..1024 pieces, 1..256 sides, at most 8 million cells, 1..16 setups, 1..4096 assemblies, 1..1000000 states".into());
        }
        for key in [
            "limit",
            "repeat",
            "grip",
            "seat",
            "empty",
            "done",
            "axis",
            "jaws",
            "prior",
            "pilot",
            "family",
            "reach",
            "corner",
            "width",
            "stock",
            "face_stock",
            "collision",
            "supply",
            "future",
            "size",
            "unknown",
        ] {
            if !p.rules.get(key).is_some_and(|r| {
                matches!(
                    key,
                    "width" | "reach" | "corner" | "stock" | "face_stock" | "collision"
                ) == r.limit.is_some()
                    && [&r.name, &r.source, &r.blocks, &r.why]
                        .iter()
                        .all(|s| !s.trim().is_empty())
            }) {
                return Err(format!("missing rule or evidence: {key}"));
            }
        }
        if p.rules.len() != 21
            || !["tap", "ream", "bore"]
                .iter()
                .all(|k| p.pilots.iter().any(|v| v.as_str() == *k))
            || !["pilot", "drill", "tap", "ream", "bore"]
                .iter()
                .all(|k| p.holes.iter().any(|v| v.as_str() == *k))
            || p.roles.values().flatten().any(|f| kind(f).is_none())
            || p.change_minutes.is_some_and(|v| !v.is_finite() || v < 0.)
        {
            return Err("unknown rule, cutter family or negative change time".into());
        }
        for s in &self.sides {
            if s.needs
                .iter()
                .chain(&s.loses_grip_after)
                .chain(&s.jaws)
                .any(|&i| i >= n)
                || s.setup_minutes.is_some_and(|v| !v.is_finite() || v < 0.)
            {
                return Err(format!("bad piece or cost on {}", s.label));
            }
        }
        for f in &self.features {
            if f.programs_by_tool
                .as_ref()
                .is_some_and(|counts| counts.len() != self.tools.len())
                || (f.blind && f.through_clearance_mm.is_some())
                || (f.no_inside_corner && f.corner_mm.is_some())
                || axis(f.axis).is_err()
                || !p.roles.contains_key(&f.kind)
                || f.other_axes.iter().any(|&a| axis(a).is_err())
                || f.center_mm
                    .is_some_and(|a| a.iter().any(|x| !x.is_finite()))
                || f.through_clearance_mm.is_some_and(|x| !x.is_finite())
                || [f.limits_mm, f.pilot_mm, f.band()]
                    .into_iter()
                    .flatten()
                    .any(|x| !crate::fit::finite_range(x))
                || f.needs.iter().any(|&i| i >= n)
                || [
                    f.depth_mm,
                    f.corner_mm,
                    f.max_diameter_mm,
                    f.slot_height_mm,
                    f.neck_space_mm,
                    f.nominal_mm,
                    f.general_mm,
                ]
                .into_iter()
                .flatten()
                .any(|v| !v.is_finite() || v < 0.)
            {
                return Err(format!(
                    "bad role, dimension or prerequisite on {}",
                    f.label
                ));
            }
        }
        for t in &self.tools {
            if kind(&t.family).is_none()
                || !t.diameter_mm.is_finite()
                || t.diameter_mm <= 0.
                || [
                    t.flute_mm,
                    t.stickout_mm,
                    t.unit_mm,
                    t.thickness_mm,
                    t.neck_mm,
                    t.neck_diameter_mm,
                    t.shoulder_mm,
                ]
                .into_iter()
                .flatten()
                .any(|v| !v.is_finite() || v <= 0.)
            {
                return Err(format!("unknown cutter or invalid size on {}", t.label));
            }
        }
        Ok(())
    }

    pub(crate) fn tables(&self, p: &Policy) -> Result<Tables, String> {
        self.validate(p)?;
        let mut prices = BTreeMap::new();
        for (i, q) in self.quotes.iter().enumerate() {
            if q.side >= self.sides.len()
                || q.feature >= self.features.len()
                || q.tool >= self.tools.len()
                || q.minutes.is_some_and(|v| !v.is_finite() || v < 0.)
                || [q.clearance_mm, q.load_pct]
                    .into_iter()
                    .flatten()
                    .any(|v| !v.is_finite())
                || q.source.trim().is_empty()
                || prices.insert((q.side, q.feature, q.tool), i).is_some()
            {
                return Err(format!("invalid or duplicate quote {i}"));
            }
        }
        let mut tables = vec![];
        for (s, side) in self.sides.iter().enumerate() {
            let up = axis(side.axis)?;
            let mut row = vec![];
            for (i, f) in self.features.iter().enumerate() {
                let aligned = axis(f.axis)?.dot(up) > 1. - 1e-10
                    || f.other_axes.iter().any(|&a| aligned(a, side.axis));
                if !aligned {
                    row.push(Site {
                        aligned,
                        cells: vec![],
                    });
                    continue;
                }
                let mut cells = Vec::with_capacity(self.tools.len());
                for (j, t) in self.tools.iter().enumerate() {
                    let quote = prices.get(&(s, i, j)).copied();
                    let clearance = quote.and_then(|q| self.quotes[q].clearance_mm);
                    let match_role = p.roles[&f.kind].contains(&t.family);
                    let block = if !match_role {
                        Some(Block("family", format!("{} on {}", t.family, f.kind)))
                    } else if t.available == Some(false) && t.buyable == Some(false) {
                        Some(Block(
                            "supply",
                            format!("{}: 0 available, 0 obtainable", t.label),
                        ))
                    } else {
                        p.fit(self, i, t, clearance)
                    };
                    cells.push(Cell { block, quote });
                }
                row.push(Site { aligned, cells });
            }
            tables.push(row);
        }
        Ok(tables)
    }
}

//! The machine property sheet (issue #287): a `.mch` restated as
//! grouped, read-only rows for the Machines pane.
//!
//! Provenance: our own layout, specced from the `.mch` grammar in
//! `assets/machines/AGENTS.md`; group names and row words are ours.
//!
//! Numbers are shown AS THE FILE STATES THEM, in the file's own length
//! unit - the reader scales an inch file to mm for the checker, but a
//! person reading their machine wants the numbers they typed. An
//! unstated value says so; it is never shown as a zero.

use serde_json::Value;

use camcraft_post::machine::AxisLimits;
use super::validate::{axis_parts, head_parts};
use super::{Kind, Machine};

/// One collapsible group of the sheet: a title and its (label, value)
/// rows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PropGroup {
    pub title: String,
    pub rows: Vec<(String, String)>,
}

impl PropGroup {
    fn new(title: &str) -> Self {
        Self { title: title.to_owned(), rows: Vec::new() }
    }

    fn row(&mut self, label: impl Into<String>, value: impl Into<String>) {
        self.rows.push((label.into(), value.into()));
    }
}

const UNSTATED: &str = "not stated";

/// A stated list of three lengths (#1970) as `[0, 0, 150] mm`; anything
/// else as its JSON, so a malformed value is visible as itself.
fn vector(v: &Value, unit: &str) -> String {
    match v.as_array().map(|a| a.iter().map(Value::as_f64).collect::<Option<Vec<f64>>>()) {
        Some(Some(xs)) => format!("[{}] {unit}", xs.iter().map(|x| format!("{x}")).collect::<Vec<_>>().join(", ")),
        _ => v.to_string(),
    }
}

/// A stated true/false, in words (#1970).
fn yes_no(v: &Value) -> String {
    match v.as_bool() {
        Some(true) => "yes".to_owned(),
        Some(false) => "no".to_owned(),
        None => v.to_string(),
    }
}

/// The axis as the file states its stroke, for the one readout wording.
/// Only a millimetre file: the wording names mm, and the sheet shows the
/// file's own unit.
fn stated_axis(name: &str, part: &Value, rotary: bool, len: &str) -> Option<AxisLimits> {
    let a = AxisLimits { name: name.to_owned(), rotary, stroke: part.get("stroke").and_then(Value::as_f64), ..Default::default() };
    (len == "mm" && a.shown_stroke().is_some()).then_some(a)
}

/// A stated value as text: a number plainly, anything else as its JSON
/// (so a malformed value is visible as itself), absence as "not stated".
fn val(v: Option<&Value>, unit: &str) -> String {
    match v {
        None | Some(Value::Null) => UNSTATED.to_owned(),
        Some(Value::Number(n)) => match n.as_f64() {
            Some(x) if unit.is_empty() => format!("{x}"),
            Some(x) => format!("{x} {unit}"),
            None => n.to_string(),
        },
        Some(Value::String(s)) => s.clone(),
        Some(other) => other.to_string(),
    }
}

/// The rigid-tapping row (#786): what the stated capability does to a
/// program, not a bare JSON boolean. Anything else shows as itself (the
/// validator names it).
fn tapping(v: Option<&Value>) -> String {
    match v {
        Some(Value::Bool(true)) => "yes".to_owned(),
        Some(Value::Bool(false)) => "no - tap cycles are refused".to_owned(),
        None | Some(Value::Null) => format!("{UNSTATED} - not limited"),
        Some(other) => other.to_string(),
    }
}

/// The sheet's groups: General, Axes, Spindle, Tool station, Coolants,
/// Posts. `raw` is the file's JSON, `m` the reader's view of it.
pub(crate) fn groups(raw: &Value, m: &Machine, k: Option<Kind>, posts: &[&str]) -> Vec<PropGroup> {
    let len = if m.units.as_deref() == Some("inch") { "in" } else { "mm" };
    let mut out = Vec::new();

    let mut g = PropGroup::new("General");
    g.row("Model", val(raw.pointer("/general/model"), ""));
    g.row("Vendor", val(raw.pointer("/general/vendor"), ""));
    if let Some(control) = &m.controller_identity {
        g.row("Control", &control.model);
        g.row("NC software", &control.nc_software);
        if let Some(options) = &control.installed_options {
            g.row("Installed control options", if options.is_empty() { "None".into() } else { options.join(", ") });
        }
    }
    if let Some(mode) = m.tool_change {
        g.row("Tool change", match mode {
            super::ToolChangeMode::Manual => "Manual",
            super::ToolChangeMode::ManualRetractTop => "Manual at the physical upper change position",
            super::ToolChangeMode::Changer => "Automatic tool changer",
        });
    }
    if let Some(rule) = m.d_number {
        g.row("D number", match rule {
            super::DNumberRule::FirstEdge => "First cutting edge (D1)",
            super::DNumberRule::ToolNumber => "Equal to the tool number",
        });
    }
    let declared = raw.pointer("/general/kind").and_then(Value::as_str).filter(|w| !w.is_empty());
    g.row(
        "Kind",
        match (declared, k) {
            (Some(w), _) => w.to_owned(),
            (None, Some(k)) => format!("{} (inferred from the axes)", k.word()),
            (None, None) => UNSTATED.to_owned(),
        },
    );
    g.row("Length unit", val(raw.pointer("/kinematics/default/units/length"), ""));
    g.row("Angle unit", val(raw.pointer("/kinematics/default/units/angle"), ""));
    g.row("Spindles", m.spindles.map_or_else(|| UNSTATED.to_owned(), |n| n.to_string()));
    // #1970: the control's tool-tip control, on a machine with a rotary.
    let rtcp = raw.pointer("/controller/rtcp").filter(|v| !v.is_null());
    if rtcp.is_some() || m.axes.iter().any(|a| a.rotary) {
        g.row("Tool-tip control (RTCP)", rtcp.map_or_else(|| UNSTATED.to_owned(), yes_no));
    }
    out.push(g);

    let mut g = PropGroup::new("Axes");
    let ctrl = raw.pointer("/controller/synced_configuration/parts");
    for (name, part, rotary) in axis_parts(raw) {
        let (dist, rate) = if rotary { ("deg", "deg/min") } else { (len, if len == "in" { "in/min" } else { "mm/min" }) };
        let t = part.get("travel");
        let travel = match stated_axis(&name, part, rotary, len) {
            // #6595: a stroke reads as the stroke, with the derived band explained.
            Some(a) => format!("{} ({})", a.readout(), a.readout_detail()),
            None => match (t.and_then(|t| t.get("min")), t.and_then(|t| t.get("max"))) {
                (None, None) => format!("travel {UNSTATED}"),
                (lo, hi) => format!("travel {} .. {}", val(lo, ""), val(hi, dist)),
            },
        };
        let c = ctrl.and_then(|c| c.get(name.as_str()));
        let mut s = format!(
            "{}, {travel}, feed {}, rapid {}",
            if rotary { "rotary" } else { "linear" },
            val(c.and_then(|c| c.get("max_normal_speed")), rate),
            val(c.and_then(|c| c.get("max_rapid_speed")), rate),
        );
        if rotary {
            s.push_str(&format!(", about {}", val(part.get("axis"), "")));
            // #1970: the trunnion keys of #1962, each only where stated.
            for key in ["pivot", "offset"] {
                if let Some(v) = part.get(key).filter(|v| !v.is_null()) {
                    s.push_str(&format!(", {key} {}", vector(v, len)));
                }
            }
            if let Some(v) = part.get("zero_offset").filter(|v| !v.is_null()) {
                s.push_str(&format!(", zero offset {}", val(Some(v), "deg")));
            }
            if let Some(v) = part.get("rollover").filter(|v| !v.is_null()) {
                s.push_str(&format!(", rollover {}", yes_no(v)));
            }
        }
        g.row(name, s);
    }
    if g.rows.is_empty() {
        g.row("Axes", "none stated");
    }
    out.push(g);

    let heads = head_parts(raw);
    let head = heads.iter().find(|h| h.get("spindle").is_some_and(|s| !s.is_null())).or(heads.first());
    let sp = head.and_then(|h| h.get("spindle"));
    let mut g = PropGroup::new("Spindle");
    g.row("Min speed", val(sp.and_then(|s| s.get("min_speed")), "rpm"));
    g.row("Max speed", val(sp.and_then(|s| s.get("max_speed")), "rpm"));
    g.row("Power", val(sp.and_then(|s| s.get("power")), "kW"));
    if let Some(r) = sp.and_then(|s| s.get("ranges")).and_then(Value::as_array) {
        for (i, r) in r.iter().enumerate() {
            g.row(
                format!("Range {}", i + 1),
                format!("{} .. {}", val(r.get("min_speed"), ""), val(r.get("max_speed"), "rpm")),
            );
        }
    }
    g.row("Rigid tapping", tapping(sp.and_then(|s| s.get("rigid_tapping"))));
    g.row("Body diameter", val(sp.and_then(|s| s.get("body_diameter")), len));
    g.row("Body length", val(sp.and_then(|s| s.get("body_length")), len));
    out.push(g);

    let ts = head.and_then(|h| h.get("tool_station"));
    let mut g = PropGroup::new("Tool station");
    g.row("Max tool length", val(ts.and_then(|t| t.get("max_tool_length")), len));
    g.row("Max tool diameter", val(ts.and_then(|t| t.get("max_tool_diameter")), len));
    g.row("Tools", val(raw.pointer("/tooling/number_of_tools"), ""));
    g.row(
        "Live tool",
        match &m.live_tool {
            Some(l) => format!(
                "C on {}, C off {}, spindle on {}, spindle off {}",
                l.c_axis_on, l.c_axis_off, l.spindle_on, l.spindle_off
            ),
            None => UNSTATED.to_owned(),
        },
    );
    out.push(g);

    let mut g = PropGroup::new("Coolants");
    for c in &m.coolants {
        g.row(c.name.clone(), if c.m_code.is_empty() { "no code".to_owned() } else { c.m_code.clone() });
    }
    if g.rows.is_empty() {
        g.row("Coolants", "none stated");
    }
    out.push(g);

    let mut g = PropGroup::new("Posts");
    g.row("Built-in posts", if posts.is_empty() { "none".to_owned() } else { posts.join(", ") });
    out.push(g);
    out
}

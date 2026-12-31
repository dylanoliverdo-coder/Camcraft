//! The motion rules over every recorded milling golden that has its `.cl`: no false refusal.
//! Inputs follow plan 5.4: the stock is the XY box of the planned cut end points, from the lowest
//! cut less 1 mm up to a top of 0 or 1; tool radius 0; clearance and retract at the highest planned
//! rapid; a wide stroke. A plan with cycles is swept at top 0 only: its R plane is the top Z0, so a
//! top of 1 would be an input with the R plane inside the stock.

use std::path::Path;

use camcraft_cl::cl::text::from_text;
use camcraft_gcode::readback::{plan_op, OpFacts, PlanFrame, PlanKind, Report, RuleId, StockBox, Unit};
use camcraft_gcode::Dialect;

use super::{Case, WIDE};

/// The first `T` word of the program, else 1.
fn first_tool(text: &str) -> u32 {
    for l in text.lines() {
        let code = l.split('(').next().unwrap_or("");
        let b = code.as_bytes();
        for i in 0..b.len() {
            if b[i].eq_ignore_ascii_case(&b'T') && (i == 0 || b[i - 1] == b' ') {
                let digits: String = code[i + 1..].chars().take_while(char::is_ascii_digit).collect();
                if let Ok(n) = digits.parse() {
                    return n;
                }
            }
        }
    }
    1
}

/// The case of one golden, or `None` when its `.cl` does not plan (an operation read-back does not cover).
pub fn golden_case(text: &str, cl: &str, dialect: Dialect, unit: Unit, top: f64) -> Option<(Case, bool)> {
    let path = from_text(cl).ok()?;
    let tool = first_tool(text);
    let probe = OpFacts { name: "op", tool_number: tool, clearance_z: 1e6, retract_z: 1e6, work_offset: Some(1) };
    let p0 = plan_op(&path, &probe, &PlanFrame::IDENTITY).ok()?;
    let zmax = p0.moves.iter().filter(|m| m.kind == PlanKind::Rapid).map(|m| m.to[2]).fold(p0.start[2], f64::max);
    let facts = OpFacts { name: "op", tool_number: tool, clearance_z: zmax, retract_z: zmax, work_offset: Some(1) };
    let p = plan_op(&path, &facts, &PlanFrame::IDENTITY).ok()?;
    let (mut lo, mut hi) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
    for m in p.moves.iter().filter(|m| m.kind != PlanKind::Rapid) {
        for a in 0..3 {
            lo[a] = lo[a].min(m.to[a]);
            hi[a] = hi[a].max(m.to[a]);
        }
    }
    let cycles = !p.cycles.is_empty();
    let mut case = Case::new(text, dialect, unit, vec![p]).with_travel(WIDE);
    case.ops[0].stock = Some(StockBox { min: [lo[0], lo[1], lo[2] - 1.0], max: [hi[0], hi[1], top] });
    case.ops[0].tool_radius = 0.0;
    Some((case, cycles))
}

fn motion_findings(r: &Report) -> Vec<(&'static str, usize, String)> {
    r.findings
        .iter()
        .filter(|f| matches!(f.rule, RuleId::RapidInStock | RuleId::Clearance | RuleId::TravelLimits))
        .map(|f| (f.rule.id(), f.line, f.message.clone()))
        .collect()
}

#[test]
fn no_milling_golden_is_refused_by_the_motion_rules() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../app/tests/golden");
    let posts: [(&str, Dialect, Unit); 18] = [
        ("", Dialect::fanuc(), Unit::Millimeters),
        ("doosan-dnm", Dialect::fanuc(), Unit::Millimeters),
        ("mazak", Dialect::fanuc(), Unit::Millimeters),
        ("haas", Dialect::haas(), Unit::Millimeters),
        ("tormach", Dialect::tormach(), Unit::Inches),
        ("linuxcnc", Dialect::linuxcnc(), Unit::Millimeters),
        ("mach3", Dialect::linuxcnc(), Unit::Millimeters),
        ("mach4", Dialect::linuxcnc(), Unit::Millimeters),
        ("grbl", Dialect::grblhal(), Unit::Millimeters),
        ("grblhal", Dialect::grblhal(), Unit::Millimeters),
        ("fluidnc", Dialect::grblhal(), Unit::Millimeters),
        ("tinyg", Dialect::tinyg(), Unit::Millimeters),
        ("carvera", Dialect::carvera(), Unit::Millimeters),
        ("richauto", Dialect::fanuc(), Unit::Millimeters),
        ("inch/fanuc", Dialect::fanuc(), Unit::Inches),
        ("inch/haas", Dialect::haas(), Unit::Inches),
        ("inch/doosan-dnm", Dialect::fanuc(), Unit::Inches),
        ("inch/tormach", Dialect::tormach(), Unit::Inches),
    ];
    let mut swept = 0usize;
    let mut refused = Vec::new();
    for (post, dialect, unit) in &posts {
        let Ok(rd) = std::fs::read_dir(root.join("nc").join(post)) else { continue };
        let mut names: Vec<_> = rd.filter_map(Result::ok).map(|e| e.path()).collect();
        names.sort();
        for nc in names.iter().filter(|p| p.extension().and_then(|e| e.to_str()) == Some("nc")) {
            let stem = nc.file_stem().and_then(|s| s.to_str()).unwrap_or("").to_string();
            let (Ok(text), Ok(cl)) = (std::fs::read_to_string(nc), std::fs::read_to_string(root.join(format!("{stem}.cl"))))
            else {
                continue;
            };
            let u = if text.contains("G20") { Unit::Inches } else if text.contains("G21") { Unit::Millimeters } else { *unit };
            for top in [0.0, 1.0] {
                let Some((case, cycles)) = golden_case(&text, &cl, dialect.clone(), u, top) else { continue };
                if cycles && top > 0.0 {
                    continue;
                }
                swept += 1;
                let report = case.run();
                for rule in [RuleId::RapidInStock, RuleId::Clearance] {
                    if let Some(camcraft_gcode::readback::Status::NotChecked(w)) = report.status(rule) {
                        println!("NOT CHECKED top {top} {post}/{stem} {}: {w}", rule.id());
                    }
                }
                let found = motion_findings(&report);
                if !found.is_empty() {
                    refused.push(format!("top {top} {post}/{stem}: {found:?}"));
                }
            }
        }
    }
    assert!(swept > 150, "only {swept} programs swept");
    assert!(refused.is_empty(), "{} refused:\n{}", refused.len(), refused.join("\n"));
    println!("{swept} golden runs, none refused by the motion rules");
}

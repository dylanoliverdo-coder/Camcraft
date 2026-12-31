//! Setup-sheet cutting time (#7222): one row per operation of the setup's
//! slice of the program that posts - feed length, cutting and rapid
//! minutes, share - then the totals with the tool changes apart and the
//! line of what is and is not counted. The numbers are
//! [`crate::program_time`]'s, the ones MCP returns.
//! Provenance: our own text; machine-shop setup-sheet convention,
//! behaviour only - see the module doc in `setup_sheet/mod.rs`.

use flecs_ecs::prelude::World;

use super::{minutes, mm};
use crate::program_time;
use crate::tool_list::TOOL_CHANGE_S;

pub(super) fn render_cut_time(world: &World, ctx: Option<&str>, out: &mut String) {
    let p = program_time::for_setup(world, ctx);
    out.push_str("CUTTING TIME (estimate, by operation)\n");
    if p.ops.is_empty() {
        out.push_str("  (no operations in this setup's program)\n\n");
        return;
    }
    out.push_str(&format!(
        "  {:>2}  {:<12} {:<14} {:>10} {:>8} {:>9} {:>6}\n",
        "#", "NAME", "TOOL", "FEED mm", "CUT min", "RAPID min", "SHARE%"
    ));
    for (i, op) in p.ops.iter().enumerate() {
        let tool = if op.tool.is_empty() { "-" } else { op.tool.as_str() };
        match (op.time.as_ref(), p.share(op)) {
            (Some(t), Some(share)) => out.push_str(&format!(
                "  {:>2}  {:<12} {:<14} {:>10} {:>8} {:>9} {:>6.1}\n",
                i + 1,
                op.name,
                tool,
                mm(t.cut_mm),
                minutes(t.cut_s / 60.0),
                minutes(t.rapid_s / 60.0),
                share * 100.0,
            )),
            _ => out.push_str(&format!(
                "  {:>2}  {:<12} {:<14} {:>10} {:>8} {:>9} {:>6}\n",
                i + 1,
                op.name,
                tool,
                "-",
                "-",
                "-",
                "-"
            )),
        }
    }
    out.push_str(&format!(
        "  CUTTING {} min (drill-cycle dwells {} min)  RAPID {} min\n",
        minutes(p.cut_s() / 60.0),
        minutes(p.dwell_s() / 60.0),
        minutes(p.rapid_s() / 60.0),
    ));
    out.push_str(&format!(
        "  TOOL CHANGES {} x {:.0} s = {} min  TOTAL {} min\n",
        p.tool_changes,
        TOOL_CHANGE_S,
        minutes(p.tool_change_s() / 60.0),
        minutes(p.total_s() / 60.0),
    ));
    let missing = p.not_current();
    if !missing.is_empty() {
        out.push_str(&format!("  Not current, no time and not in the totals: {}\n", missing.join(", ")));
    }
    out.push_str(&format!("  {}\n", program_time::counted()));
    out.push_str(&format!("  {}\n\n", p.not_counted_text()));
}

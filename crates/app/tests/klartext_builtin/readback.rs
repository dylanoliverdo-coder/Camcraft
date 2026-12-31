//! Read a posted Klartext program back and hold it to the plan of the world's operations (#2227).
//! Provenance: CamCraft's own read-back (`camcraft_gcode::readback`, plan of #5761) over the app's
//! operations; HEIDENHAIN iTNC 530 user's manual 533 190-22 for the program forms.
#![allow(dead_code)]

use camcraft_app::{model, posting, setup, tool_numbers};
use camcraft_gcode::readback::{
    check, plan_op, CheckInput, ExpectedPlan, Limits, OpContext, OpFacts, PlanFrame, PlanKind, Report, RuleId,
    Status, Unit, READBACK_TRAVERSE_END_Z,
};
use camcraft_gcode::{parse_klartext_with, KlartextOptions, ParseOptions};
use flecs_ecs::prelude::World;

/// The Klartext reader alone: every line of the program reads, or the refusal names its block.
/// The traverse end of `M140 MB MAX` is read-back's assumed height.
pub fn reads_whole(program: &str) -> Result<(), String> {
    let options = KlartextOptions { tool_axis_max_z: Some(READBACK_TRAVERSE_END_Z), ..KlartextOptions::default() };
    parse_klartext_with(program, &options).map(|_| ()).map_err(|e| {
        let head: Vec<&str> = program.lines().take(4).collect();
        format!("unread: {e}; the program starts {head:?}")
    })
}

/// The expected plan of every operation of the world, in posting order, and its operation data.
/// Clearance and retract are the highest planned rapid (the golden sweep's rule); no stock is
/// stated, so `rapid-in-stock` is not judged here.
pub fn plan_of(world: &World) -> Result<(ExpectedPlan, Vec<OpContext>), String> {
    let numbers = tool_numbers::numbers(world)?;
    let mut ops = Vec::new();
    let mut ctx = Vec::new();
    for (name, e) in setup::operation_order(world) {
        let op = model::operation_of(world, &e).ok_or_else(|| format!("{name}: no operation"))?;
        let tp = model::toolpath_of(world, &e).ok_or_else(|| format!("{name}: no toolpath"))?;
        let tool = numbers
            .iter()
            .find(|(n, _)| *n == op.tool)
            .map(|(_, t)| *t)
            .ok_or_else(|| format!("{name}: tool {} has no number", op.tool))?;
        let (wcs, origin) = posting::wcs_context(world, op.setup.as_deref());
        let offset = u8::try_from(wcs).ok().filter(|w| (1..=6).contains(w));
        let frame = PlanFrame { origin, sign: [1.0; 3] };
        let probe = OpFacts { name: &name, tool_number: tool, clearance_z: 1e6, retract_z: 1e6, work_offset: offset };
        let p0 = plan_op(&tp.path, &probe, &frame).map_err(|e| format!("{name}: plan: {e:?}"))?;
        let top = p0.moves.iter().filter(|m| m.kind == PlanKind::Rapid).map(|m| m.to[2]).fold(p0.start[2], f64::max);
        let z = top + origin[2];
        let facts = OpFacts { name: &name, tool_number: tool, clearance_z: z, retract_z: z, work_offset: offset };
        ops.push(plan_op(&tp.path, &facts, &frame).map_err(|e| format!("{name}: plan: {e:?}"))?);
        ctx.push(OpContext { stock: None, tool_radius: 0.0, length_offset: Some(tool) });
    }
    Ok((ExpectedPlan { ops }, ctx))
}

/// The read-back report of a posted Klartext `program` against the plan of `world`.
pub fn readback(world: &World, program: &str) -> Result<Report, String> {
    let (plan, ops) = plan_of(world)?;
    let klartext = KlartextOptions::default();
    let input = CheckInput {
        text: program,
        options: &ParseOptions::default(),
        klartext: Some(&klartext),
        unit: Unit::Millimeters,
        plan: &plan,
        ops: &ops,
        travel: [None; 3],
        path_tolerance: None,
        blends: false,
        limits: Limits::DEFAULT,
    };
    check(&input, &|| false).map_err(|c| format!("cancelled: {c:?}"))
}

/// What is wrong in a report of a program that must read back and match its plan: a finding, a
/// failed rule, or `readable`, `plan-match` or `coverage` not judged. The motion rules may be not
/// judged (no stock is stated); never failed.
pub fn problems(report: &Report) -> Vec<String> {
    let mut out: Vec<String> = report.findings.iter().map(|f| format!("{} line {}: {}", f.rule.id(), f.line, f.message)).collect();
    for c in &report.checks {
        let must = matches!(c.rule, RuleId::Readable | RuleId::PlanMatch | RuleId::Coverage);
        match &c.status {
            Status::Fail => out.push(format!("{} fails", c.rule.id())),
            Status::NotChecked(why) if must => out.push(format!("{} not checked: {why}", c.rule.id())),
            _ => {}
        }
    }
    out
}

/// Post the world's setup and read the program back: `Ok(Err(refusal))` when the post refuses
/// (visibly), `Ok(Ok(problems))` when it posts.
pub fn post_and_read(world: &World) -> Result<Result<Vec<String>, String>, String> {
    let posted = match posting::post_setup_unwritten(world) {
        Ok(p) => p,
        Err(why) => return Ok(Err(why)),
    };
    reads_whole(&posted.program)?;
    let report = readback(world, &posted.program)?;
    let mut out = problems(&report);
    // The program around the first finding, so that a red sweep shows the posted text.
    if let Some(f) = report.findings.first() {
        let from = f.line.saturating_sub(12);
        for (i, l) in posted.program.lines().enumerate().skip(from).take(20) {
            out.push(format!("  {:>5} | {l}", i + 1));
        }
    }
    Ok(Ok(out))
}
